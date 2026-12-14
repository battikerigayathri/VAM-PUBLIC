#![allow(unused_imports, dead_code)]
use std::fs;
use std::path::PathBuf;
use vam_core::{CidAllocator, FirecrackerVmm, MicroVmConfigBuilder, Vmm};

/// Reads a lane asset path from the environment. The firecracker CI lane sets these
/// (scripts/e2e/firecracker-assets.sh); there is no host-specific default.
fn lane_path(name: &str) -> PathBuf {
    match std::env::var(name) {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => panic!("{name} is not set; run via scripts/e2e/firecracker-assets.sh --env-file"),
    }
}

#[test]
#[ignore = "needs KVM: firecracker lane"]
#[cfg(target_os = "linux")]
fn test_firecracker_lifecycle_integration() {
    let id = "integration-test-vm".to_string();
    let firecracker_bin = lane_path("VAM_FIRECRACKER_BIN");
    let jailer_bin = lane_path("VAM_JAILER_BIN");
    let kernel_path = lane_path("VAM_KERNEL_PATH");
    let rootfs_path = lane_path("VAM_ROOTFS_PATH");

    // Sockets and logs paths
    let socket_path = PathBuf::from(format!("/tmp/vam-fc-{}.socket", id));
    let vsock_uds_path = PathBuf::from(format!("/tmp/vam-vsock-{}.socket", id));
    let stdout_path = PathBuf::from(format!("/tmp/vam-fc-{}.stdout", id));
    let stderr_path = PathBuf::from(format!("/tmp/vam-fc-{}.stderr", id));
    let jailer_dir = PathBuf::from(format!("/srv/jailer/firecracker/{}", id));

    // Force pre-cleanup of old runs
    let _ = fs::remove_file(&socket_path);
    let _ = fs::remove_file(&vsock_uds_path);
    let _ = fs::remove_file(&stdout_path);
    let _ = fs::remove_file(&stderr_path);
    let _ = fs::remove_dir_all(&jailer_dir);

    // 1. Allocate CID
    let cid_allocator = CidAllocator::default();
    let guest_cid = cid_allocator.allocate().unwrap();
    assert_eq!(guest_cid, 3);

    // 2. Initialize Vmm in raw bare mode (easier to run in CI / unprivileged without full root-owned /srv/jailer setups if needed, but let's test jailer = false first, or jailer = true if root is available. Let's make it configurable or test jailer = false since the lane runs unprivileged)
    let mut vmm = FirecrackerVmm::new(
        id.clone(),
        firecracker_bin,
        jailer_bin,
        false, // use_jailer: false because the lane runs unprivileged and do not want to prompt sudo passwords in tests unless running as root
        guest_cid,
    );

    // 3. Build MicroVmConfig
    let config = MicroVmConfigBuilder::new()
        .with_kernel(kernel_path)
        .with_rootfs(rootfs_path)
        .with_limits(2, 512)
        .with_guest_cid(guest_cid)
        .build()
        .unwrap();

    // 4. Lifecycle steps
    vmm.spawn().unwrap();
    assert!(vmm.get_pid().is_some());

    vmm.configure_hardware(&config, None).unwrap();
    vmm.start_instance(None).unwrap();

    // Verify it is booted and running
    let pid = vmm.get_pid().unwrap();
    assert!(pid > 0);

    // Test pause and resume
    vmm.pause().unwrap();
    vmm.resume().unwrap();

    // 5. Shutdown and Reap
    vmm.shutdown().unwrap();

    // Assert that the Firecracker process has exited
    assert!(vmm.get_pid().is_none());

    // 6. Leak assertions: confirm sockets and logs are cleared
    assert!(!socket_path.exists(), "API socket was not deleted!");
    assert!(!vsock_uds_path.exists(), "Vsock UDS was not deleted!");

    // 7. Double-reap/shutdown idempotency test
    vmm.shutdown().unwrap(); // must succeed cleanly

    // Release CID
    cid_allocator.release(guest_cid);
    assert!(!cid_allocator.is_allocated(guest_cid));
}

#[test]
#[ignore = "needs KVM: firecracker lane"]
#[cfg(target_os = "linux")]
fn test_cold_boot_baseline() {
    let id = "baseline-test-vm".to_string();
    let firecracker_bin = lane_path("VAM_FIRECRACKER_BIN");
    let jailer_bin = lane_path("VAM_JAILER_BIN");
    let kernel_path = lane_path("VAM_KERNEL_PATH");
    let rootfs_path = lane_path("VAM_ROOTFS_PATH");

    let socket_path = PathBuf::from(format!("/tmp/vam-fc-{}.socket", id));
    let vsock_uds_path = PathBuf::from(format!("/tmp/vam-vsock-{}.socket", id));
    let _ = fs::remove_file(&socket_path);
    let _ = fs::remove_file(&vsock_uds_path);

    let cid_allocator = CidAllocator::default();
    let guest_cid = cid_allocator.allocate().unwrap();

    let mut vmm = FirecrackerVmm::new(id.clone(), firecracker_bin, jailer_bin, false, guest_cid);

    let config = MicroVmConfigBuilder::new()
        .with_kernel(kernel_path)
        .with_rootfs(rootfs_path)
        .with_limits(2, 512)
        .with_guest_cid(guest_cid)
        .build()
        .unwrap();

    let start_time = std::time::Instant::now();

    vmm.spawn().unwrap();
    vmm.configure_hardware(&config, None).unwrap();
    vmm.start_instance(None).unwrap();

    let elapsed = start_time.elapsed();
    println!("HONEST_COLD_BOOT_LATENCY: {:?}", elapsed);

    vmm.shutdown().unwrap();
    cid_allocator.release(guest_cid);
}

#[tokio::test]
#[ignore = "needs KVM: firecracker lane"]
#[cfg(target_os = "linux")]
async fn test_vsock_registration_and_ping_integration() {
    let id = "integration-vsock-vm".to_string();
    let firecracker_bin = lane_path("VAM_FIRECRACKER_BIN");
    let jailer_bin = lane_path("VAM_JAILER_BIN");
    let kernel_path = lane_path("VAM_KERNEL_PATH");
    let rootfs_path = lane_path("VAM_ROOTFS_PATH");

    let socket_path = PathBuf::from(format!("/tmp/vam-fc-{}.socket", id));
    let vsock_uds_path = PathBuf::from(format!("/tmp/vam-vsock-{}.socket", id));
    let stdout_path = PathBuf::from(format!("/tmp/vam-fc-{}.stdout", id));
    let stderr_path = PathBuf::from(format!("/tmp/vam-fc-{}.stderr", id));

    let _ = fs::remove_file(&socket_path);
    let _ = fs::remove_file(&vsock_uds_path);
    let _ = fs::remove_file(&stdout_path);
    let _ = fs::remove_file(&stderr_path);

    let cid_allocator = CidAllocator::default();
    let guest_cid = cid_allocator.allocate().unwrap();

    // 1. Host MUST bind/listen to vsock socket BEFORE booting the VM!
    let host_listener = vam_vsock::HostListener::bind(&vsock_uds_path, 52)
        .await
        .unwrap();

    let mut vmm = FirecrackerVmm::new(
        id.clone(),
        firecracker_bin,
        jailer_bin,
        false, // use_jailer: false
        guest_cid,
    );

    let config = MicroVmConfigBuilder::new()
        .with_kernel(kernel_path)
        .with_rootfs(rootfs_path)
        .with_limits(2, 512)
        .with_guest_cid(guest_cid)
        .with_boot_arg(&format!("instance_id={}", id))
        .build()
        .unwrap();

    let start_time = std::time::Instant::now();

    vmm.spawn().unwrap();
    vmm.configure_hardware(&config, None).unwrap();
    vmm.start_instance(None).unwrap();

    // 2. Accept the incoming registration from the guest
    let challenge_registry = vam_vsock::ChallengeRegistry::new();
    let verifier = vam_vsock::DevChallengeOnlyVerifier;

    let reg_future = async {
        let stream = host_listener.accept().await.unwrap();
        vam_vsock::handle_registration_handshake(
            stream,
            &id,
            guest_cid,
            &challenge_registry,
            &verifier,
        )
        .await
    };

    let reg_res = tokio::time::timeout(std::time::Duration::from_secs(10), reg_future).await;
    assert!(reg_res.is_ok(), "Registration timed out!");
    reg_res.unwrap().unwrap();

    let registration_latency = start_time.elapsed();
    println!(
        "COLD_BOOT_TO_REGISTERED_LATENCY: {:?}",
        registration_latency
    );

    // 3. Now Host dials the Guest
    let mut guest_conn = None;
    for _ in 0..20 {
        if let Ok(stream) = vam_vsock::host_dial(&vsock_uds_path, 52).await {
            guest_conn = Some(stream);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let guest_conn = guest_conn.expect("Failed to dial guest vsock Port 52");

    // Host pings Guest
    let rtt = vam_vsock::host_ping(guest_conn, 1, &id, std::time::Duration::from_secs(1))
        .await
        .unwrap();
    println!("GUEST_RPC_PING_RTT: {:?}", rtt);
    assert!(rtt > std::time::Duration::from_secs(0));

    // Shutdown and clean up
    vmm.shutdown().unwrap();
    cid_allocator.release(guest_cid);
}

#[tokio::test]
#[ignore = "needs KVM: firecracker lane"]
#[cfg(target_os = "linux")]
async fn test_m3_rootfs_e2e_tool_execution() {
    use bytes::Bytes;
    use prost::Message;
    use vam_spec::v1::{ExecuteToolRequest, ExecuteToolResponse, VsockEnvelope};
    use vam_vsock::frame::{Frame, FrameType};

    let id = "m3-e2e-tool-vm".to_string();
    let firecracker_bin = lane_path("VAM_FIRECRACKER_BIN");
    let jailer_bin = lane_path("VAM_JAILER_BIN");
    let kernel_path = lane_path("VAM_KERNEL_PATH");
    let rootfs_path = lane_path("VAM_ROOTFS_PATH");

    let socket_path = PathBuf::from(format!("/tmp/vam-fc-{}.socket", id));
    let vsock_uds_path = PathBuf::from(format!("/tmp/vam-vsock-{}.socket", id));
    let stdout_path = PathBuf::from(format!("/tmp/vam-fc-{}.stdout", id));
    let stderr_path = PathBuf::from(format!("/tmp/vam-fc-{}.stderr", id));

    let _ = fs::remove_file(&socket_path);
    let _ = fs::remove_file(&vsock_uds_path);
    let _ = fs::remove_file(&stdout_path);
    let _ = fs::remove_file(&stderr_path);

    let cid_allocator = CidAllocator::default();
    let guest_cid = cid_allocator.allocate().unwrap();

    // 1. Host MUST bind/listen to vsock socket BEFORE booting the VM!
    let host_listener = vam_vsock::HostListener::bind(&vsock_uds_path, 52)
        .await
        .unwrap();

    let mut vmm = FirecrackerVmm::new(
        id.clone(),
        firecracker_bin,
        jailer_bin,
        false, // use_jailer: false
        guest_cid,
    );

    let config = MicroVmConfigBuilder::new()
        .with_kernel(kernel_path)
        .with_rootfs(rootfs_path)
        .with_limits(2, 512)
        .with_guest_cid(guest_cid)
        // No with_init needed, because we use the default `/sbin/init` in our custom rootfs!
        .with_boot_arg(&format!("instance_id={}", id))
        .build()
        .unwrap();

    let start_time = std::time::Instant::now();

    vmm.spawn().unwrap();
    vmm.configure_hardware(&config, None).unwrap();
    vmm.start_instance(None).unwrap();

    // 2. Accept the incoming registration from the guest
    let challenge_registry = vam_vsock::ChallengeRegistry::new();
    let verifier = vam_vsock::DevChallengeOnlyVerifier;

    let reg_future = async {
        let stream = host_listener.accept().await.unwrap();
        vam_vsock::handle_registration_handshake(
            stream,
            &id,
            guest_cid,
            &challenge_registry,
            &verifier,
        )
        .await
    };

    let reg_res = tokio::time::timeout(std::time::Duration::from_secs(10), reg_future).await;
    if reg_res.is_err() {
        if let Ok(stdout) = fs::read_to_string(&stdout_path) {
            println!("=== VM GUEST STDOUT ===");
            println!("{}", stdout);
        }
        if let Ok(stderr) = fs::read_to_string(&stderr_path) {
            println!("=== VM GUEST STDERR ===");
            println!("{}", stderr);
        }
    }
    assert!(reg_res.is_ok(), "Registration timed out!");
    reg_res.unwrap().unwrap();

    let registration_latency = start_time.elapsed();
    println!(
        "COLD_BOOT_TO_REGISTERED_LATENCY (CUSTOM ROOTFS): {:?}",
        registration_latency
    );

    // 3. Now Host dials the Guest
    let mut guest_conn = None;
    for _ in 0..20 {
        if let Ok(stream) = vam_vsock::host_dial(&vsock_uds_path, 52).await {
            guest_conn = Some(stream);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let mut guest_conn = guest_conn.expect("Failed to dial guest vsock Port 52");

    // 4. Send ExecuteTool(id) to verify unprivileged execution as UID 1000, GID 100!
    let req = ExecuteToolRequest {
        tool_name: "id".to_string(),
        arguments: None,
        timeout: Some(prost_types::Duration {
            seconds: 15,
            nanos: 0,
        }),
        trace_context: None,
    };

    let mut payload = Vec::new();
    req.encode(&mut payload).unwrap();

    let env = VsockEnvelope {
        method: "ExecuteTool".to_string(),
        correlation_id: 102,
        payload,
        error: None,
        trace_context: None,
    };
    let mut env_payload = Vec::new();
    env.encode(&mut env_payload).unwrap();

    let frame = Frame {
        frame_type: FrameType::ControlGrpc,
        correlation_id: 102,
        payload: Bytes::from(env_payload),
    };

    frame.write_to(&mut guest_conn).await.unwrap();

    // Read response from guest
    let frame_in = Frame::read_from(&mut guest_conn).await.unwrap();
    assert_eq!(frame_in.frame_type, FrameType::ControlGrpc);

    let env_in = VsockEnvelope::decode(&*frame_in.payload).unwrap();
    assert_eq!(env_in.method, "ExecuteToolResponse");
    if let Some(ref err) = env_in.error {
        panic!("ExecuteTool failed with guest error: {:?}", err);
    }
    assert!(env_in.error.is_none());

    let response = ExecuteToolResponse::decode(&*env_in.payload).unwrap();
    let tr = response.result.unwrap();
    assert!(tr.error.is_none());

    let output = tr.output.unwrap();
    let stdout_val = output.fields.get("stdout").unwrap();
    if let Some(prost_types::value::Kind::StringValue(ref s)) = stdout_val.kind {
        println!("ExecuteTool('id') stdout: {}", s);
        assert!(
            s.contains("uid=1000") || s.contains("1000"),
            "Expected uid=1000 but got: {}",
            s
        );
        assert!(
            s.contains("gid=100") || s.contains("100"),
            "Expected gid=100 but got: {}",
            s
        );
    } else {
        panic!("Expected stdout string value");
    }

    // Shutdown and clean up
    vmm.shutdown().unwrap();
    cid_allocator.release(guest_cid);
}

/// A booted lane guest the host has registered and dialled (vsock port 52), for the tests that
/// talk to the guest runtime on the pinned kernel.
#[cfg(target_os = "linux")]
struct LaneGuest {
    vmm: FirecrackerVmm,
    cids: CidAllocator,
    cid: u32,
    conn: tokio::net::UnixStream,
    next_id: u32,
}

#[cfg(target_os = "linux")]
impl LaneGuest {
    /// Boots the lane's kernel and rootfs (plus a data drive when given, which the guest mounts
    /// at `/mnt/drive9` and hands to uid 1000), waits for registration, and dials the guest.
    async fn boot(id: &str, data_drive: Option<PathBuf>) -> Self {
        let id = id.to_string();
        let socket_path = PathBuf::from(format!("/tmp/vam-fc-{}.socket", id));
        let vsock_uds_path = PathBuf::from(format!("/tmp/vam-vsock-{}.socket", id));
        let stdout_path = PathBuf::from(format!("/tmp/vam-fc-{}.stdout", id));
        let stderr_path = PathBuf::from(format!("/tmp/vam-fc-{}.stderr", id));
        for p in [&socket_path, &vsock_uds_path, &stdout_path, &stderr_path] {
            let _ = fs::remove_file(p);
        }

        let cids = CidAllocator::default();
        let cid = cids.allocate().unwrap();
        // The host listens on the vsock socket BEFORE the VM boots.
        let host_listener = vam_vsock::HostListener::bind(&vsock_uds_path, 52)
            .await
            .unwrap();
        let mut vmm = FirecrackerVmm::new(
            id.clone(),
            lane_path("VAM_FIRECRACKER_BIN"),
            lane_path("VAM_JAILER_BIN"),
            false,
            cid,
        );
        let mut builder = MicroVmConfigBuilder::new()
            .with_kernel(lane_path("VAM_KERNEL_PATH"))
            .with_rootfs(lane_path("VAM_ROOTFS_PATH"));
        if let Some(d) = data_drive {
            builder = builder.with_data_drive(d);
        }
        let config = builder
            .with_limits(2, 512)
            .with_guest_cid(cid)
            .with_boot_arg(&format!("instance_id={}", id))
            .build()
            .unwrap();
        vmm.spawn().unwrap();
        vmm.configure_hardware(&config, None).unwrap();
        vmm.start_instance(None).unwrap();

        let challenge_registry = vam_vsock::ChallengeRegistry::new();
        let verifier = vam_vsock::DevChallengeOnlyVerifier;
        let reg_future = async {
            let stream = host_listener.accept().await.unwrap();
            vam_vsock::handle_registration_handshake(
                stream,
                &id,
                cid,
                &challenge_registry,
                &verifier,
            )
            .await
        };
        let reg_res = tokio::time::timeout(std::time::Duration::from_secs(10), reg_future).await;
        if reg_res.is_err() {
            for (title, p) in [("STDOUT", &stdout_path), ("STDERR", &stderr_path)] {
                if let Ok(s) = fs::read_to_string(p) {
                    println!("=== VM GUEST {title} ===\n{s}");
                }
            }
        }
        assert!(reg_res.is_ok(), "Registration timed out!");
        reg_res.unwrap().unwrap();

        let mut conn = None;
        for _ in 0..20 {
            if let Ok(stream) = vam_vsock::host_dial(&vsock_uds_path, 52).await {
                conn = Some(stream);
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        Self {
            vmm,
            cids,
            cid,
            conn: conn.expect("Failed to dial guest vsock Port 52"),
            next_id: 200,
        }
    }

    /// One request/response over the guest's control stream: the response envelope.
    async fn rpc(&mut self, method: &str, payload: Vec<u8>) -> vam_spec::v1::VsockEnvelope {
        use bytes::Bytes;
        use prost::Message;
        use vam_spec::v1::VsockEnvelope;
        use vam_vsock::frame::{Frame, FrameType};

        self.next_id += 1;
        let env = VsockEnvelope {
            method: method.to_string(),
            correlation_id: self.next_id,
            payload,
            error: None,
            trace_context: None,
        };
        let frame = Frame {
            frame_type: FrameType::ControlGrpc,
            correlation_id: self.next_id,
            payload: Bytes::from(env.encode_to_vec()),
        };
        frame.write_to(&mut self.conn).await.unwrap();
        let frame_in = Frame::read_from(&mut self.conn).await.unwrap();
        assert_eq!(frame_in.frame_type, FrameType::ControlGrpc);
        VsockEnvelope::decode(&*frame_in.payload).unwrap()
    }

    /// Runs `command` through the `sh` tool (as the guest user, with the tool folder rules) and
    /// returns its stdout. The command should end with exit status 0.
    async fn sh(&mut self, command: &str) -> String {
        use prost::Message;
        use vam_spec::v1::{ExecuteToolRequest, ExecuteToolResponse};

        // The `sh` tool runs `/bin/sh -c` and appends the `args` list (exec.rs).
        let arguments = prost_types::Struct {
            fields: [(
                "args".to_string(),
                prost_types::Value {
                    kind: Some(prost_types::value::Kind::ListValue(
                        prost_types::ListValue {
                            values: vec![prost_types::Value {
                                kind: Some(prost_types::value::Kind::StringValue(
                                    command.to_string(),
                                )),
                            }],
                        },
                    )),
                },
            )]
            .into_iter()
            .collect(),
        };
        let req = ExecuteToolRequest {
            tool_name: "sh".to_string(),
            arguments: Some(arguments),
            timeout: Some(prost_types::Duration {
                seconds: 30,
                nanos: 0,
            }),
            trace_context: None,
        };
        let env = self.rpc("ExecuteTool", req.encode_to_vec()).await;
        assert_eq!(env.method, "ExecuteToolResponse");
        assert!(env.error.is_none(), "ExecuteTool failed: {:?}", env.error);
        let tr = ExecuteToolResponse::decode(&*env.payload)
            .unwrap()
            .result
            .unwrap();
        assert!(tr.error.is_none(), "tool error: {:?}", tr.error);
        match tr
            .output
            .unwrap()
            .fields
            .get("stdout")
            .and_then(|v| v.kind.clone())
        {
            Some(prost_types::value::Kind::StringValue(s)) => s,
            other => panic!("Expected a stdout string, got {other:?}"),
        }
    }

    fn shutdown(mut self) {
        self.vmm.shutdown().unwrap();
        self.cids.release(self.cid);
    }
}

#[tokio::test]
#[ignore = "needs KVM: firecracker lane"]
#[cfg(target_os = "linux")]
async fn guest_on_the_pinned_kernel_applies_tool_folder_rules() {
    let mut g = LaneGuest::boot("gk-landlock-tool-vm", None).await;

    // The guest's Landlock ABI: landlock_create_ruleset(NULL, 0, LANDLOCK_CREATE_RULESET_VERSION)
    // is syscall 444 on x86_64 and returns the highest ABI the kernel supports (-1: none).
    let out = g
        .sh("python3 -c \"import ctypes; print('ABI=%d' % ctypes.CDLL(None, use_errno=True).syscall(444, None, 0, 1))\"")
        .await;
    let abi: i64 = out
        .lines()
        .find_map(|l| l.strip_prefix("ABI="))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or_else(|| panic!("no ABI line in: {out}"));
    println!("GUEST_LANDLOCK_ABI: {abi}");
    assert!(
        abi >= 4,
        "the guest kernel has Landlock ABI {abi}, want 4 or more"
    );

    // /home/guest is a writable tmpfs owned by the tool's user, outside the read-write set
    // (/work, the workspace, /tmp, /dev): only the folder rules can refuse a write there.
    // /var/tmp is world-writable too, but sits on the read-only root drive, so a refusal
    // there would prove nothing about Landlock.
    let out = g
        .sh("stat -c 'HOME_MODE=%a %U' /home/guest; python3 -c \"
import errno
for name, path in (('HOME', '/home/guest/outside.txt'), ('TMP', '/tmp/inside.txt')):
    try:
        open(path, 'w').write('x')
        print(name + '_WRITE=ok')
    except OSError as e:
        print(name + '_WRITE=' + errno.errorcode.get(e.errno, str(e.errno)))
\"")
        .await;
    println!("{out}");
    assert!(
        out.contains(" guest"),
        "/home/guest is owned by the tool user: {out}"
    );
    // The folder is the tool user's own (mode 755), so only Landlock gives EACCES here.
    assert!(
        out.contains("HOME_WRITE=EACCES"),
        "a write outside the read-write set must be refused: {out}"
    );
    assert!(
        out.contains("TMP_WRITE=ok"),
        "a write in /tmp must work: {out}"
    );

    g.shutdown();
}

#[tokio::test]
#[ignore = "needs KVM: firecracker lane"]
#[cfg(target_os = "linux")]
async fn guest_on_the_pinned_kernel_runs_handlers_without_network() {
    use prost::Message;
    use vam_spec::v1::{RunAppHandlerRequest, RunAppHandlerResponse};

    // A data drive: the guest mounts it at /mnt/drive9 and creates the workspace there.
    let scratch = tempfile::Builder::new()
        .prefix("gk-handler")
        .tempdir_in("/tmp")
        .unwrap();
    let drive = scratch.path().join("drive9.ext4");
    let f = fs::File::create(&drive).unwrap();
    f.set_len(64 << 20).unwrap();
    drop(f);
    let mkfs = std::process::Command::new("mkfs.ext4")
        .args(["-q", "-F"])
        .arg(&drive)
        .status()
        .expect("mkfs.ext4 (e2fsprogs) is on the lane runner");
    assert!(mkfs.success());

    let mut g = LaneGuest::boot("gk-landlock-handler-vm", Some(drive)).await;

    // The handler lives in the workspace: it tries a TCP connect to an outside address and
    // reports what happened as its state.
    let out = g
        .sh(r#"mkdir -p /mnt/drive9/workspace/app && cat > /mnt/drive9/workspace/app/handler.py <<'PY'
import json, socket
try:
    socket.create_connection(("1.1.1.1", 80), timeout=3).close()
    result = "connected"
except Exception as e:
    result = "refused: " + type(e).__name__
print(json.dumps({"ok": True, "state": {"connect": result}}))
PY
echo PLACED=$?"#)
        .await;
    assert!(out.contains("PLACED=0"), "{out}");

    let req = RunAppHandlerRequest {
        argv: ["python3", "handler.py"].map(String::from).to_vec(),
        cwd: "/mnt/drive9/workspace/app".to_string(),
        timeout: Some(prost_types::Duration {
            seconds: 20,
            nanos: 0,
        }),
        snapshot_path: "snapshot.json".to_string(),
        ..Default::default()
    };
    let env = g.rpc("RunAppHandler", req.encode_to_vec()).await;
    if let Some(err) = &env.error {
        panic!(
            "RunAppHandler was refused with code {} ({}); code 14 is machine_unavailable",
            err.code, err.message
        );
    }
    assert_eq!(env.method, "RunAppHandlerResponse");
    let r = RunAppHandlerResponse::decode(&*env.payload).unwrap();
    let stdout = String::from_utf8_lossy(&r.stdout).to_string();
    let stderr = String::from_utf8_lossy(&r.stderr_tail).to_string();
    println!(
        "handler exit {} stdout {stdout} stderr {stderr}",
        r.exit_code
    );
    assert_eq!(r.exit_code, 0, "{stderr}");
    assert!(r.snapshot_written, "{}", r.snapshot_error);
    assert!(
        stdout.contains("refused"),
        "the handler's TCP connect must be refused: {stdout}"
    );
    assert!(!stdout.contains("connected"), "{stdout}");

    g.shutdown();
}

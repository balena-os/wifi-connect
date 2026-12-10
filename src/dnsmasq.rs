use std::fs;
use std::path::Path;
use std::process::{Child, Command};
use std::thread;
use std::time::Duration;

use network_manager::Device;
use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;

use config::Config;
use errors::*;

const DNSMASQ: &str = "dnsmasq";

fn dnsmasq_args(config: &Config, device: &Device) -> Vec<String> {
    vec![
        format!("--address=/#/{}", config.gateway),
        format!("--dhcp-range={}", config.dhcp_range),
        format!("--dhcp-option=option:router,{}", config.gateway),
        format!("--interface={}", device.interface()),
        "--keep-in-foreground".to_string(),
        "--bind-interfaces".to_string(),
        "--except-interface=lo".to_string(),
        "--conf-file".to_string(),
        "--no-hosts".to_string(),
    ]
}

pub fn start_dnsmasq(config: &Config, device: &Device) -> Result<Child> {
    let args = dnsmasq_args(config, device);

    stop_stale_dnsmasq(&args);

    Command::new(DNSMASQ)
        .args(&args)
        .spawn()
        .chain_err(|| ErrorKind::Dnsmasq)
}

pub fn stop_dnsmasq(dnsmasq: &mut Child) -> Result<()> {
    dnsmasq.kill()?;

    dnsmasq.wait()?;

    Ok(())
}

/// Stop dnsmasq instances left behind by an earlier run that died without
/// cleaning up (crash, abort, SIGKILL). dnsmasq calls setsid() even when kept
/// in the foreground, so it outlives our process and process group, keeps the
/// DHCP and DNS sockets, and makes the new instance fail with "Address already
/// in use". Only processes running dnsmasq with exactly the arguments we are
/// about to use are stopped, so other dnsmasq instances are left alone.
fn stop_stale_dnsmasq(args: &[String]) {
    let entries = match fs::read_dir("/proc") {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.filter_map(|entry| entry.ok()) {
        let pid = match entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
        {
            Some(pid) => pid,
            None => continue,
        };

        if !is_dnsmasq_with_args(pid, args) {
            continue;
        }

        warn!("Stopping stale dnsmasq from an earlier run (pid {})", pid);

        if kill(Pid::from_raw(pid), Signal::SIGTERM).is_err() {
            continue;
        }

        if !wait_for_exit(pid, args) {
            let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
            wait_for_exit(pid, args);
        }
    }
}

fn is_dnsmasq_with_args(pid: i32, args: &[String]) -> bool {
    let cmdline = match fs::read(format!("/proc/{}/cmdline", pid)) {
        Ok(cmdline) => cmdline,
        Err(_) => return false,
    };

    let mut argv = cmdline
        .split(|&byte| byte == 0)
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>();

    // cmdline is NUL-terminated, which leaves an empty last element
    if argv.last().map_or(false, |arg| arg.is_empty()) {
        argv.pop();
    }

    match argv.split_first() {
        Some((program, rest)) => {
            Path::new(program.as_ref()).file_name() == Some(DNSMASQ.as_ref())
                && rest.len() == args.len()
                && rest.iter().zip(args).all(|(a, b)| a == b)
        }
        None => false,
    }
}

/// Wait up to 5 seconds for the process to go away. A zombie that its new
/// parent has not reaped yet has an empty cmdline, so it counts as gone: it
/// no longer holds any sockets.
fn wait_for_exit(pid: i32, args: &[String]) -> bool {
    for _ in 0..50 {
        if !is_dnsmasq_with_args(pid, args) {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }

    false
}

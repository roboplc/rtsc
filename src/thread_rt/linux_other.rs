pub use super::linux::{apply, get};
use super::Scheduling;
use crate::{Error, Result};
use std::process::Command;

struct ChrtSchedArgument(&'static str);

impl From<Scheduling> for ChrtSchedArgument {
    fn from(value: Scheduling) -> Self {
        match value {
            Scheduling::RoundRobin => ChrtSchedArgument("--rr"),
            Scheduling::FIFO => ChrtSchedArgument("--fifo"),
            Scheduling::Idle => ChrtSchedArgument("--idle"),
            Scheduling::Batch => ChrtSchedArgument("--batch"),
            Scheduling::DeadLine => ChrtSchedArgument("--deadline"),
            Scheduling::Other => ChrtSchedArgument("--other"),
        }
    }
}

pub(super) fn scheduler(tid: libc::c_int) -> Result<(Scheduling, i32)> {
    if tid == 0 {
        let mut policy = 0;
        let mut param: libc::sched_param = unsafe { std::mem::zeroed() };
        let rc =
            unsafe { libc::pthread_getschedparam(libc::pthread_self(), &mut policy, &mut param) };
        if rc != 0 {
            return Err(std::io::Error::from_raw_os_error(rc).into());
        }
        return Ok((policy.try_into()?, param.sched_priority));
    }
    // A kernel TID is not a pthread_t. musl's sched_get* wrappers return ENOSYS.
    let output = Command::new("chrt")
        .env("LC_ALL", "C")
        .arg("-p")
        .arg(tid.to_string())
        .output()?;
    if !output.status.success() {
        return Err(Error::Failed(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut fields = text
        .lines()
        .filter_map(|line| line.rsplit_once(": ").map(|(_, v)| v));
    let policy = match fields.next() {
        Some("SCHED_OTHER") => Scheduling::Other,
        Some("SCHED_BATCH") => Scheduling::Batch,
        Some("SCHED_IDLE") => Scheduling::Idle,
        Some("SCHED_FIFO") => Scheduling::FIFO,
        Some("SCHED_RR") => Scheduling::RoundRobin,
        Some("SCHED_DEADLINE") => Scheduling::DeadLine,
        _ => return Err(Error::InvalidData(text.to_string())),
    };
    let priority = fields
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| Error::InvalidData(text.to_string()))?;
    Ok((policy, priority))
}

pub(super) fn set_scheduler(tid: libc::c_int, policy: Scheduling, priority: i32) -> Result<()> {
    if tid == 0 {
        let mut param: libc::sched_param = unsafe { std::mem::zeroed() };
        param.sched_priority = priority;
        let rc =
            unsafe { libc::pthread_setschedparam(libc::pthread_self(), policy.into(), &param) };
        if rc != 0 {
            return Err(Error::RTSchedSetScheduler(
                std::io::Error::from_raw_os_error(rc).to_string(),
            ));
        }
        return Ok(());
    }
    let output = Command::new("chrt")
        .arg(ChrtSchedArgument::from(policy).0)
        .arg("-p")
        .arg(priority.to_string())
        .arg(tid.to_string())
        .output()?;
    if !output.status.success() {
        return Err(Error::RTSchedSetScheduler(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(())
}

pub fn prealloc_heap(size: usize) -> Result<()> {
    if size == 0 {
        return Ok(());
    }
    Err(Error::Unimplemented)
}

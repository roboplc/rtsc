pub use super::linux::{apply, get};
use super::Scheduling;
use crate::{Error, Result};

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
    // Linux struct sched_param is a single int; musl's POSIX type has extra fields.
    let mut priority: libc::c_int = 0;
    let policy = unsafe { libc::syscall(libc::SYS_sched_getscheduler, tid) };
    if policy == -1 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: the kernel writes one int to a live, aligned output parameter.
    if unsafe { libc::syscall(libc::SYS_sched_getparam, tid, &raw mut priority) } == -1 {
        return Err(std::io::Error::last_os_error().into());
    }
    let policy = libc::c_int::try_from(policy).map_err(|e| Error::InvalidData(e.to_string()))?;
    Ok((policy.try_into()?, priority))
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
    let policy = libc::c_int::from(policy);
    // SAFETY: the Linux scheduler reads a single int from this pointer.
    if unsafe {
        libc::syscall(
            libc::SYS_sched_setscheduler,
            tid,
            policy,
            &raw const priority,
        )
    } == -1
    {
        return Err(Error::RTSchedSetScheduler(
            std::io::Error::last_os_error().to_string(),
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

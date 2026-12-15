pub use super::linux::{apply, get};
use super::Scheduling;
use crate::{Error, Result};

pub(super) fn scheduler(tid: libc::c_int) -> Result<(Scheduling, i32)> {
    let policy = unsafe { libc::sched_getscheduler(tid) };
    if policy < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let mut param = libc::sched_param { sched_priority: 0 };
    if unsafe { libc::sched_getparam(tid, &mut param) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok((policy.try_into()?, param.sched_priority))
}

pub(super) fn set_scheduler(tid: libc::c_int, policy: Scheduling, priority: i32) -> Result<()> {
    let param = libc::sched_param {
        sched_priority: priority,
    };
    if unsafe { libc::sched_setscheduler(tid, policy.into(), &param) } != 0 {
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
    let user_id = unsafe { libc::getuid() };
    if user_id != 0 {
        return Err(Error::AccessDenied);
    }
    let page_size = unsafe {
        if libc::mallopt(libc::M_MMAP_MAX, 0) != 1 {
            return Err(Error::Failed(
                "unable to disable mmap for allocation of large mem regions".to_owned(),
            ));
        }
        if libc::mallopt(libc::M_TRIM_THRESHOLD, -1) != 1 {
            return Err(Error::Failed("unable to disable trimming".to_owned()));
        }
        if libc::mlockall(libc::MCL_FUTURE) == -1 {
            return Err(Error::Failed("unable to lock memory pages".to_owned()));
        };
        usize::try_from(libc::sysconf(libc::_SC_PAGESIZE)).expect("Page size too large")
    };
    let mut heap_mem = vec![0_u8; size];
    std::hint::black_box(move || {
        for i in (0..size).step_by(page_size) {
            heap_mem[i] = 0xff;
        }
    })();
    Ok(())
}

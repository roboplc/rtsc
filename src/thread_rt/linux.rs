use super::{Params, Scheduling};
use crate::{Error, Result};

impl From<Scheduling> for libc::c_int {
    fn from(value: Scheduling) -> Self {
        match value {
            Scheduling::RoundRobin => libc::SCHED_RR,
            Scheduling::FIFO => libc::SCHED_FIFO,
            Scheduling::Idle => libc::SCHED_IDLE,
            Scheduling::Batch => libc::SCHED_BATCH,
            Scheduling::DeadLine => DEADLINE,
            Scheduling::Other => libc::SCHED_OTHER,
        }
    }
}

// Linux UAPI; not exposed by every libc target.
const DEADLINE: libc::c_int = 6;

impl TryFrom<libc::c_int> for Scheduling {
    type Error = Error;
    fn try_from(raw: libc::c_int) -> Result<Self> {
        match raw & !0x4000_0000 {
            // SCHED_RESET_ON_FORK
            libc::SCHED_OTHER => Ok(Self::Other),
            libc::SCHED_FIFO => Ok(Self::FIFO),
            libc::SCHED_RR => Ok(Self::RoundRobin),
            libc::SCHED_BATCH => Ok(Self::Batch),
            libc::SCHED_IDLE => Ok(Self::Idle),
            DEADLINE => Ok(Self::DeadLine),
            _ => Err(Error::InvalidData(format!(
                "unknown scheduling policy: {raw}"
            ))),
        }
    }
}

pub fn get(tid: libc::c_int) -> Result<Params> {
    let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
    if unsafe { libc::sched_getaffinity(tid, std::mem::size_of_val(&set), &mut set) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let cpu_ids = (0..libc::CPU_SETSIZE as usize)
        .filter(|&cpu| unsafe { libc::CPU_ISSET(cpu, &set) })
        .collect();
    let (scheduling, priority) = super::os::scheduler(tid)?;
    Ok(Params {
        cpu_ids,
        scheduling,
        priority: Some(priority),
    })
}

pub fn apply(tid: libc::c_int, params: &Params) -> Result<()> {
    if !params.cpu_ids.is_empty() {
        let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
        for &cpu in &params.cpu_ids {
            if cpu >= libc::CPU_SETSIZE as usize {
                return Err(Error::InvalidData(format!("invalid CPU id: {cpu}")));
            }
            unsafe { libc::CPU_SET(cpu, &mut set) };
        }
        if unsafe { libc::sched_setaffinity(tid, std::mem::size_of_val(&set), &set) } != 0 {
            return Err(Error::RTSchedSetAffinity(
                std::io::Error::last_os_error().to_string(),
            ));
        }
    }
    if let Some(priority) = params.priority {
        let policy = if priority == 0 {
            Scheduling::Other
        } else {
            params.scheduling
        };
        super::os::set_scheduler(tid, policy, priority)?;
    }
    Ok(())
}

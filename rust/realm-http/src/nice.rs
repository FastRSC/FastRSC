//! The cards' threads below the worlds: each made `nice` steps lower in priority than the process's own, at most 19.
//! Linux keeps a nice value a thread (`setpriority(PRIO_PROCESS, tid)`), so the rest of the process keeps its own.

/// The calling thread made `nice` steps lower than the process; a refusal is left as it is (the card is drawn anyway).
pub fn lower_this_thread(nice: i32) {
    if nice <= 0 {
        return;
    }
    let process = rustix::process::getpriority_process(None).unwrap_or(0);
    let tid = rustix::thread::gettid();
    let _ = rustix::process::setpriority_process(Some(tid), (process + nice).min(19));
}

/// The calling thread's nice value.
pub fn of_this_thread() -> i32 {
    rustix::process::getpriority_process(Some(rustix::thread::gettid())).unwrap_or(0)
}

//! UI adapter for explicit, bounded read-only port checks.
use crate::{
    AppWindow,
    discovery::{
        AuthorizedCheckOptions, AuthorizedTarget, CheckProfile, TcpTransport, run_authorized_checks,
    },
    storage::Repository,
};
use slint::ComponentHandle;
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub fn setup(window: &AppWindow, _repo: Rc<RefCell<Repository>>) {
    let cancelled = Arc::new(AtomicBool::new(false));
    let token = cancelled.clone();
    window.on_stop_active_checks(move || {
        token.store(true, Ordering::Release);
    });
    let weak = window.as_weak();
    window.on_start_active_checks(move ||{
        let Some(w)=weak.upgrade() else{return};
        if w.get_active_checks_busy() || w.get_demo_mode(){return;}
        if !w.get_active_checks_authorized(){w.set_active_checks_status("Confirm permission for the exact targets shown below.".into());return;}
        let targets=w.get_active_check_targets().split([',',';','\n',' ']).filter(|s|!s.is_empty()).map(|s|AuthorizedTarget::new(s,s)).collect::<Vec<_>>();
        let ports=w.get_active_check_ports().split([',',';',' ']).filter(|s|!s.is_empty()).map(str::parse::<u16>).collect::<Result<Vec<_>,_>>();
        let Ok(ports)=ports else{w.set_active_checks_status("Enter comma-separated ports from 1 to 65535.".into());return};
        let options=AuthorizedCheckOptions{targets,ports,timeout:Duration::from_secs(3),profile:match w.get_active_check_profile(){1=>CheckProfile::Http,2=>CheckProfile::Https,_=>CheckProfile::Tcp}};
        cancelled.store(false,Ordering::Release);let cancelled=cancelled.clone();
        w.set_active_checks_progress(0.0);w.set_active_checks_busy(true);w.set_active_checks_output("".into());let weak=w.as_weak();
        std::thread::spawn(move ||{
            let report=run_authorized_checks(options,&TcpTransport,cancelled,|done,total,status|{
                let text=format!("{done}/{total}: {status}");let _=weak.upgrade_in_event_loop(move |w|{w.set_active_checks_status(text.into());w.set_active_checks_progress(if total==0{0.0}else{done as f32/total as f32});});
            });
            let _=weak.upgrade_in_event_loop(move |w|{
                w.set_active_checks_busy(false);
                match report {
                    Ok(report)=>{
                        let text=report.observations.iter().map(|o|format!("{}:{} | {:?} ({} ms) | {}",o.target,o.port,o.status,o.elapsed_ms,o.detail)).collect::<Vec<_>>().join("\n");
                        w.set_active_checks_output(text.into());w.set_active_checks_status(format!("{}: {} results. TCP Open means a connection was accepted. HTTP status is not a health verdict; HTTPS requires a trusted certificate. No assets were changed.",if report.stopped{"Stopped"}else{"Completed"},report.observations.len()).into());
                    },Err(error)=>w.set_active_checks_status(error.into()),
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_reset_permission_and_start_without_permission_never_runs() {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("test window");
        setup(
            &w,
            Rc::new(RefCell::new(Repository::in_memory().expect("repository"))),
        );
        w.set_active_checks_authorized(true);
        w.set_active_check_targets("localhost".into());
        slint::platform::update_timers_and_animations();
        assert!(!w.get_active_checks_authorized());
        w.set_active_checks_authorized(true);
        w.set_active_check_ports("443".into());
        slint::platform::update_timers_and_animations();
        assert!(!w.get_active_checks_authorized());
        w.set_active_checks_authorized(true);
        w.set_active_check_profile(2);
        slint::platform::update_timers_and_animations();
        assert!(!w.get_active_checks_authorized());
        w.invoke_start_active_checks();
        assert!(!w.get_active_checks_busy());
        assert!(w.get_active_checks_status().contains("Confirm permission"));
    }
}

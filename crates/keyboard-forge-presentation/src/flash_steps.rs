//! Logica del pannello «Compila e flasha», senza disegno: stato dei quattro
//! passi e stato di vista (aperto, da compilazione, forzato per gli screenshot).

use keyboard_forge_application::state::{BuildFailure, BuildStatus};
use keyboard_forge_domain::{FlashPhase, FlashStep, ProblemKind, ProblemPlace, SourceProblem};

use crate::mode::DemoState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Done,
    Current,
    Pending,
    /// Il file era gia' compilato: nessuna compilazione in questo flusso.
    Skipped,
    /// Il passo in cui e' andata male.
    Failed,
}

/// Stato dei quattro passi. `step` e' la sessione di flash (`None` = si sta
/// ancora compilando); `built` dice se il file viene da una compilazione.
pub fn step_states(step: Option<&FlashStep>, has_bootloader: bool, built: bool, build_failed: bool) -> [StepState; 4] {
    use StepState::*;
    let compile = if built { Done } else { Skipped };
    match step {
        None if build_failed => [Failed, Pending, Pending, Pending],
        None => [Current, Pending, Pending, Pending],
        Some(FlashStep::WaitingForBootloader) => [compile, Current, Pending, Pending],
        Some(FlashStep::SelectFirmware | FlashStep::Flashing { .. }) => [compile, Done, Current, Pending],
        Some(FlashStep::Complete) => [compile, Done, Done, Done],
        // L'errore e' al reset se la tastiera in reset non e' mai comparsa.
        Some(FlashStep::Failed(_)) if has_bootloader => [compile, Done, Failed, Pending],
        Some(FlashStep::Failed(_)) => [compile, Failed, Pending, Pending],
    }
}

/// Stati di vista forzati (`--demo-state flash-*`), solo per gli screenshot.
#[derive(Clone, Debug)]
pub struct Forced {
    pub build: BuildStatus,
    pub step: Option<FlashStep>,
}

#[derive(Clone, Debug, Default)]
pub struct FlashView {
    pub open: bool,
    /// Il file viene da una compilazione (FlashStarted), non da un file scelto.
    pub built: bool,
    pub forced: Option<Forced>,
}

impl FlashView {
    /// Un evento `FlashStarted`: il pannello si apre e resta.
    pub fn started(&mut self) {
        self.open = true;
        self.built = true;
    }

    pub fn close(&mut self) {
        *self = Self::default();
    }
}

/// Vista forzata per gli screenshot (`--demo-state flash-*`): niente nucleo.
pub fn forced_view(state: DemoState) -> Option<FlashView> {
    let (build, step, built) = match state {
        DemoState::FlashBuild => (BuildStatus::Building("Building the firmware with QMK (this can take a minute) ...".into()), None, true),
        DemoState::FlashBuildError => (BuildStatus::Failed(BuildFailure::Text("ZSA's QMK folder is missing: expected it at ~/qmk_firmware (esempio dimostrativo)".into())), None, true),
        DemoState::FlashSourceError => {
            let problem = SourceProblem::new(ProblemPlace::Key { layer: 0, index: 4 }, ProblemKind::MacroWithHold);
            (BuildStatus::Failed(BuildFailure::Generator(problem)), None, true)
        }
        DemoState::FlashReset => (BuildStatus::Idle, Some(FlashStep::WaitingForBootloader), true),
        DemoState::FlashPick => (BuildStatus::Idle, Some(FlashStep::SelectFirmware), false),
        DemoState::FlashWriting => (BuildStatus::Idle, Some(FlashStep::Flashing { done: 9, total: 20, phase: FlashPhase::Block { n: 9, of: 20 } }), true),
        DemoState::FlashDone => (BuildStatus::Idle, Some(FlashStep::Complete), true),
        DemoState::FlashError => (BuildStatus::Idle, Some(FlashStep::Failed("The keyboard stopped answering during the write (esempio dimostrativo)".into())), true),
        _ => return None,
    };
    Some(FlashView { open: true, built, forced: Some(Forced { build, step }) })
}

#[cfg(test)]
mod tests {
    use super::StepState::*;
    use super::*;

    #[test]
    fn current_step_for_each_flash_state() {
        assert_eq!(step_states(None, false, false, false), [Current, Pending, Pending, Pending]);
        let waiting = FlashStep::WaitingForBootloader;
        assert_eq!(step_states(Some(&waiting), false, true, false), [Done, Current, Pending, Pending]);
        assert_eq!(step_states(Some(&FlashStep::SelectFirmware), true, true, false), [Done, Done, Current, Pending]);
        let writing = FlashStep::Flashing { done: 3, total: 20, phase: FlashPhase::Preparing };
        assert_eq!(step_states(Some(&writing), true, true, false), [Done, Done, Current, Pending]);
        assert_eq!(step_states(Some(&FlashStep::Complete), true, true, false), [Done; 4]);
    }

    #[test]
    fn a_chosen_file_skips_compiling() {
        let waiting = FlashStep::WaitingForBootloader;
        assert_eq!(step_states(Some(&waiting), false, false, false)[0], Skipped);
        assert_eq!(step_states(Some(&FlashStep::Complete), true, false, false)[0], Skipped);
    }

    #[test]
    fn failure_stays_on_the_step_that_failed() {
        let failed = FlashStep::Failed("no".into());
        assert_eq!(step_states(Some(&failed), false, true, false), [Done, Failed, Pending, Pending], "mai arrivato in reset");
        assert_eq!(step_states(Some(&failed), true, true, false), [Done, Done, Failed, Pending], "fallita la scrittura");
    }

    #[test]
    fn failed_build_marks_the_first_step() {
        assert_eq!(step_states(None, false, false, true), [Failed, Pending, Pending, Pending]);
    }

    #[test]
    fn started_opens_and_close_resets() {
        let mut v = FlashView::default();
        v.started();
        assert!(v.open && v.built);
        v.forced = Some(Forced { build: BuildStatus::Idle, step: None });
        v.close();
        assert!(!v.open && !v.built && v.forced.is_none());
    }

    #[test]
    fn forced_views_exist_only_for_flash_states() {
        assert!(forced_view(DemoState::FlashWriting).is_some_and(|v| v.open));
        assert!(forced_view(DemoState::None).is_none());
        assert!(!forced_view(DemoState::FlashPick).unwrap().built);
    }
}

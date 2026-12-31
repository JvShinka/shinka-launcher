//! Whether the PC is in a state to play: plug, battery, saving and mode of Windows. It only reads, through
//! documented functions. The mode of a maker's program has no common reading, so it is never guessed.
use super::preflight::Verdict;
use std::{
    ffi::c_void,
    sync::atomic::{AtomicI32, Ordering},
};
use windows::Win32::System::Power::*;

/// What Windows calls "Modo de energia". It is not the old plan: both exist at the same time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Saver,
    Efficient,
    Balanced,
    Fast,
    Fastest,
    Game,
    Other,
}

impl Mode {
    fn from_windows(mode: i32) -> Self {
        match EFFECTIVE_POWER_MODE(mode) {
            m if m == EffectivePowerModeBatterySaver => Self::Saver,
            m if m == EffectivePowerModeBetterBattery => Self::Efficient,
            m if m == EffectivePowerModeBalanced => Self::Balanced,
            m if m == EffectivePowerModeHighPerformance => Self::Fast,
            m if m == EffectivePowerModeMaxPerformance => Self::Fastest,
            m if m == EffectivePowerModeGameMode => Self::Game,
            _ => Self::Other,
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Saver => "Economia de energia",
            Self::Efficient => "Melhor eficiência energética",
            Self::Balanced => "Equilibrado",
            Self::Fast => "Alto desempenho",
            Self::Fastest => "Melhor desempenho",
            Self::Game => "Modo de jogo",
            Self::Other => "Outro modo do Windows",
        }
    }
}

/// None is what Windows did not tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    pub plugged: Option<bool>,
    pub battery: Option<bool>,
    pub charge: Option<u8>,
    pub saver: Option<bool>,
    pub mode: Option<Mode>,
    pub plan: Option<u128>,
}

pub struct Said {
    pub name: &'static str,
    pub verdict: Verdict,
    pub found: String,
    pub note: &'static str,
    /// The page of Windows' own settings where it is changed.
    pub page: Option<&'static str>,
}

pub const POWER_PAGE: &str = "ms-settings:powersleep";
pub const GRAPHICS_PAGE: &str = "ms-settings:display-advancedgraphics";

pub fn read() -> Power {
    let mut out = Power { mode: mode(), plan: plan(), ..Default::default() };
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_ok() {
        from_status(&mut out, s.ACLineStatus, s.BatteryFlag, s.BatteryLifePercent, s.SystemStatusFlag);
    }
    out
}

fn from_status(out: &mut Power, line: u8, flag: u8, percent: u8, saver: u8) {
    out.plugged = match line {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    // 128: no battery. 255: Windows could not read it.
    out.battery = (flag != 255).then_some(flag & 128 == 0);
    out.charge = (out.battery == Some(true) && percent <= 100).then_some(percent);
    out.saver = Some(saver == 1);
}

/// Windows answers through a call made as soon as somebody registers, and unregistering waits for it.
fn mode() -> Option<Mode> {
    // It lives as long as the program: were unregistering refused, Windows could still write to it.
    static ANSWER: AtomicI32 = AtomicI32::new(-1);
    unsafe extern "system" fn told(mode: EFFECTIVE_POWER_MODE, _: *const c_void) {
        ANSWER.store(mode.0, Ordering::Release);
    }
    let mut handle = std::ptr::null_mut();
    unsafe {
        PowerRegisterForEffectivePowerModeNotifications(EFFECTIVE_POWER_MODE_V2, Some(told), None, &mut handle).ok()?;
        for _ in 0..50 {
            if ANSWER.load(Ordering::Acquire) >= 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let _ = PowerUnregisterFromEffectivePowerModeNotifications(handle);
    }
    let last = ANSWER.load(Ordering::Acquire);
    (last >= 0).then(|| Mode::from_windows(last))
}

fn plan() -> Option<u128> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    let mut scheme = std::ptr::null_mut();
    unsafe {
        if PowerGetActiveScheme(None, &mut scheme).is_err() || scheme.is_null() {
            return None;
        }
        let id = (*scheme).to_u128();
        let _ = LocalFree(Some(HLOCAL(scheme.cast())));
        Some(id)
    }
}

fn plan_name(id: u128) -> &'static str {
    match id {
        0x381b4222_f694_41f0_9685_ff5bb260df2e => "Equilibrado",
        0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c => "Alto desempenho",
        0xa1841308_3541_4fab_bc81_f71556f20b4a => "Economia de energia",
        0xe9a42b02_d5df_448d_aa00_03f14749eb61 => "Desempenho máximo",
        _ => "Plano do fabricante ou criado neste PC",
    }
}
const PLAN_SAVER: u128 = 0xa1841308_3541_4fab_bc81_f71556f20b4a;

/// What each reading means for a match.
pub fn judge(p: &Power) -> Vec<Said> {
    use Verdict::*;
    let mut out = Vec::new();
    let mut put = |name, verdict, found: &str, note, page| out.push(Said { name, verdict, found: found.into(), note, page });
    let portable = p.battery == Some(true);
    match (p.battery, p.plugged) {
        (Some(false), _) => put("Alimentação", Compatible, "Computador sem bateria, ligado à tomada", "", None),
        (_, Some(true)) => put("Alimentação", Compatible, "Conectado à tomada", "", None),
        (_, Some(false)) => put("Alimentação", Attention, "Usando a bateria", "Na bateria, processador e placa trabalham com menos energia. Ligue o carregador antes de jogar.", Some(POWER_PAGE)),
        _ => put("Alimentação", Unchecked, "O Windows não informou", "", None),
    }
    if portable {
        match p.charge {
            Some(c) if c <= 20 && p.plugged != Some(true) => put("Bateria", Attention, &format!("{c}%"), "A bateria está baixa. O Windows pode reduzir o desempenho ou desligar no meio da partida.", None),
            Some(c) => put("Bateria", Compatible, &format!("{c}%"), "", None),
            None => put("Bateria", Unchecked, "Carga não informada", "", None),
        }
    }
    match p.saver {
        Some(true) => put("Economia de energia", Attention, "Ligada", "O Windows está economizando energia, e isso tira quadros. Desligue nas configurações de energia.", Some(POWER_PAGE)),
        Some(false) => put("Economia de energia", Compatible, "Desligada", "", None),
        None => put("Economia de energia", Unchecked, "O Windows não informou", "", None),
    }
    match p.mode {
        Some(m @ (Mode::Saver | Mode::Efficient)) => put("Modo de energia do Windows", Attention, m.title(), "Este modo poupa energia e pode tirar quadros. Equilibrado já serve. Melhor desempenho aumenta consumo, calor e ruído.", Some(POWER_PAGE)),
        Some(m) => put("Modo de energia do Windows", Compatible, m.title(), "", None),
        None => put("Modo de energia do Windows", Unchecked, "Esta versão do Windows não informa", "", None),
    }
    match p.plan {
        Some(PLAN_SAVER) => put("Plano de energia", Attention, plan_name(PLAN_SAVER), "É o plano antigo, no Painel de Controle, separado do modo de energia. Use Equilibrado ou Alto desempenho.", Some(POWER_PAGE)),
        Some(id) => put("Plano de energia", Compatible, plan_name(id), "", None),
        None => put("Plano de energia", Unchecked, "O Windows não informou", "", None),
    }
    if portable {
        put("Modo do fabricante", Unchecked, "Não foi possível verificar o modo do fabricante", "Armoury Crate, Vantage, MSI Center, Command Center, OMEN e NitroSense não informam o modo de um jeito oficial. Confira no programa do seu notebook.", None);
    }
    put("Limite por temperatura", Unchecked, "Não disponível", "O Windows não informa sem um programa extra, e o Shinka não instala nenhum.", None);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(p: &Power) -> bool {
        judge(p).iter().all(|s| s.verdict != Verdict::Attention)
    }

    fn power(line: u8, flag: u8, percent: u8, saver: u8) -> Power {
        let mut p = Power { mode: Some(Mode::Balanced), plan: Some(0x381b4222_f694_41f0_9685_ff5bb260df2e), ..Default::default() };
        from_status(&mut p, line, flag, percent, saver);
        p
    }
    fn verdict(p: &Power, name: &str) -> Option<Verdict> {
        judge(p).into_iter().find(|s| s.name == name).map(|s| s.verdict)
    }

    #[test]
    fn a_desktop_is_ready_and_has_no_battery_to_talk_about() {
        let p = power(1, 128, 255, 0);
        assert!(ready(&p));
        assert_eq!((verdict(&p, "Bateria"), verdict(&p, "Modo do fabricante")), (None, None));
    }

    #[test]
    fn a_notebook_away_from_the_plug_is_not_ready() {
        let p = power(0, 2, 18, 1);
        assert!(!ready(&p));
        for name in ["Alimentação", "Bateria", "Economia de energia"] {
            assert_eq!(verdict(&p, name), Some(Verdict::Attention), "{name}");
        }
        let plugged = power(1, 8, 18, 0);
        assert!(ready(&plugged), "carregando não é problema");
        assert_eq!(verdict(&plugged, "Modo do fabricante"), Some(Verdict::Unchecked));
    }

    #[test]
    fn what_windows_does_not_tell_is_never_called_good() {
        let p = Power::default();
        assert!(judge(&p).iter().all(|s| s.verdict == Verdict::Unchecked), "nada foi lido");
        let mut p = power(255, 255, 255, 0);
        assert_eq!((p.plugged, p.battery, p.charge), (None, None, None));
        p.mode = None;
        assert_eq!(verdict(&p, "Modo de energia do Windows"), Some(Verdict::Unchecked));
    }

    #[test]
    fn the_mode_and_the_old_plan_are_two_things() {
        let mut p = power(1, 128, 255, 0);
        p.mode = Some(Mode::Efficient);
        assert_eq!((verdict(&p, "Modo de energia do Windows"), verdict(&p, "Plano de energia")), (Some(Verdict::Attention), Some(Verdict::Compatible)));
        (p.mode, p.plan) = (Some(Mode::Fastest), Some(PLAN_SAVER));
        assert_eq!((verdict(&p, "Modo de energia do Windows"), verdict(&p, "Plano de energia")), (Some(Verdict::Compatible), Some(Verdict::Attention)));
    }

    /// Reads this PC for real, whatever it is.
    #[test]
    fn this_pc_answers_without_hanging() {
        let began = std::time::Instant::now();
        let p = read();
        assert!(began.elapsed().as_millis() < 1_500);
        assert!(p.saver.is_some() && p.plan.is_some(), "{p:?}");
    }
}

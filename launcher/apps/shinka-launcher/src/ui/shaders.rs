//! The page of the compiled shaders: whether they are made, what they take, and what can be done with them.
use super::{
    canvas::Canvas,
    skin,
    theme::*,
    widgets::{self, Look, Tint, button_row, card_around, disabled},
};
use crate::{
    app::{Act, App},
    core::shaders::{self, State, size},
};
use larp_ui::primitives::Rect;

/// One state in words, for this page and for the notices.
pub fn words(state: State) -> (&'static str, &'static str, Tint) {
    match state {
        State::Made => ("Shaders feitos", "Prontos para jogar. Os que faltarem são feitos durante o jogo.", Tint::Good),
        State::Listed => ("Shaders por refazer", "A lista está guardada. Eles são feitos de novo ao abrir o jogo, que demora mais nessa vez.", Tint::Advice),
        State::Missing => ("Shaders ainda não feitos", "São feitos ao abrir o jogo e nas primeiras partidas, que podem engasgar.", Tint::Advice),
    }
}

/// The weight of the launcher and its shaders, with the prepared textures apart.
pub fn total(s: &shaders::Shaders) -> String {
    let mut out = format!("Total de {}: launcher e motores {}, shaders {}.", size(s.launcher_bytes + s.bytes()), size(s.launcher_bytes), size(s.bytes()));
    if s.texture_bytes > 0 {
        out += &format!(" Fora as texturas do jogo, {}.", size(s.texture_bytes));
    }
    out
}

fn line(c: &mut Canvas, a: Rect, y: f32, name: &str, value: &str, tint: Tint) -> f32 {
    let w = c.right(value, a.right(), y, LABEL, if tint == Tint::Plain { TEXT } else { tint.ink() });
    c.fit(name, a.x, y, a.w - w - 16.0, BODY, SOFT);
    30.0
}

pub fn draw(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let root = app.root.clone().unwrap_or_default();
    if !shaders::manages(&root) {
        return c.wrap("Esta instalação não é a pasta própria do Shinka. Os shaders dela ficam com o launcher que a criou, e aqui nada é mudado.", a.x, a.y, a.w.min(760.0), BODY, SOFT);
    }
    let Some(s) = &app.shaders else {
        return c.wrap("Medindo os shaders…", a.x, a.y, a.w, BODY, MUTED);
    };
    let busy = app.busy("shaders");
    let mut y = a.y;
    y += c.wrap("Shaders são os programas que a placa de vídeo usa para desenhar o jogo. Eles são feitos uma vez neste PC e guardados para o jogo não engasgar.", a.x, y, a.w.min(820.0), BODY, SOFT) + 18.0;

    y += card_around(c, Rect::new(a.x, y, a.w, 0.0), Tint::Plain, |c, r| {
        let mut h = 0.0;
        c.text("Situação", r.x, r.y, HEAD, TEXT);
        h += 36.0;
        for (name, state, bytes) in [("Motor normal", Some(s.classic), s.classic_bytes), ("Render nativo", s.native, s.native_bytes)] {
            if let Some(state) = state {
                let (title, _, tint) = words(state);
                h += line(c, r, r.y + h, name, &format!("{title}  •  {}", size(bytes)), tint);
            }
        }
        if s.driver_bytes > 0 {
            h += line(c, r, r.y + h, "Guardados pela placa NVIDIA", &size(s.driver_bytes), Tint::Plain);
        }
        h += line(c, r, r.y + h, "Total de shaders", &size(s.bytes()), Tint::Plain);
        h += line(c, r, r.y + h, "Launcher e motores", &size(s.launcher_bytes), Tint::Plain);
        h += line(c, r, r.y + h, "Launcher com shaders", &size(s.launcher_bytes + s.bytes()), Tint::Good);
        h + line(c, r, r.y + h, "Texturas do jogo, à parte", &size(s.texture_bytes), Tint::Plain) - 6.0
    }) + 16.0;

    let rows: [(&str, String, Vec<(&str, Look, Act)>); 3] = [
        ("Refazer shaders", "Apaga os prontos e guarda a lista. Eles são feitos de novo ao abrir o jogo. Use se aparecer defeito na imagem ou depois de trocar o driver.".into(), vec![("Refazer", Look::Primary, Act::RemakeShaders)]),
        ("Excluir shaders", "Apaga os shaders e a lista para liberar espaço. O jogo faz tudo do zero, e as primeiras partidas podem engasgar.".into(), vec![("Excluir", Look::Quiet, Act::DeleteShaders)]),
        ("Mover shaders", match &s.moved {
            Some(at) if s.lost => format!("A pasta {} não está acessível. Ligue o disco antes de jogar.", at.display()),
            Some(at) => format!("Agora em {}.", at.display()),
            None => "Leva os shaders para outra pasta, também em outro disco interno. O jogo continua encontrando. Prefira um SSD.".into(),
        }, {
            let mut v = vec![("Escolher pasta", Look::Quiet, Act::PickShaders)];
            if s.moved.is_some() {
                v.push(("Voltar para a pasta do Shinka", Look::Quiet, Act::ShadersHome));
            }
            v
        }),
    ];
    for (title, about, buttons) in &rows {
        y += card_around(c, Rect::new(a.x, y, a.w, 0.0), Tint::Plain, |c, r| {
            c.text(title, r.x, r.y, HEAD, TEXT);
            let mut h = 30.0;
            h += c.wrap(about, r.x, r.y + h, r.w, SMALL, MUTED) + 12.0;
            if busy {
                let w = widgets::button_width(c, "Trabalhando…", false);
                disabled(c, Rect::new(r.x, r.y + h, w, 38.0), "Trabalhando…");
            } else {
                button_row(c, r.x, r.y + h, buttons);
            }
            h + 38.0
        }) + 12.0;
    }
    if let Some(path) = s.moved.clone().filter(|_| !s.lost).or_else(|| Some(root.join("cache"))) {
        widgets::link(c, "Abrir pasta dos shaders", a.x, y, Act::Open(path));
        y += 30.0;
    }
    c.text("Jogos salvos, ajustes e texturas nunca são tocados aqui.", a.x, y, SMALL, skin::accent());
    y + 26.0 - a.y
}

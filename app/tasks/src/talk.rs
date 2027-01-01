//! Menus and questions, on top of everything else.

use crate::draw::{SHEET, BIG, Colours, GAP, PLAIN, Scene, TALL, ease, mix, number};
use crate::state::{Menu, State, TRIAL, Todo};
use crate::{Act, Look};
use speed_window::{Role, Thing, Words, rect, wide};

/// How round a menu is.
const MENU: f32 = 18.0;

pub fn menu(s: &mut Scene, menu: &Menu, w: f32, h: f32) {
    let tall = TALL.min((h - 24.0) / menu.items.len().max(1) as f32).floor();
    let texts: Vec<Words> = menu.items.iter().map(|i| s.p.words(&wide(&i.words), PLAIN, Some((320.0, 1)))).collect();
    let one = texts.iter().fold(0f32, |m, t| m.max(t.w));
    let dab = if menu.items.iter().any(|i| i.sign.is_some() || matches!(i.todo, Todo::Look(_))) { 34.0 } else { 0.0 };
    let (mw, mh) = ((one + dab + 80.0).max(220.0), tall * texts.len() as f32 + 8.0);
    let up = menu.at.1 + mh > h - 6.0 && menu.at.1 > h / 2.0;
    let y = if up { menu.at.1 - menu.below - mh } else { menu.at.1 }.min(h - mh - 6.0).max(6.0);
    let r = rect(menu.at.0.min(w - mw - 6.0).max(6.0), y, mw, mh);
    s.spot(rect(0.0, 0.0, w, h), Act::Menu);
    let part = ease(menu.since, 0.13, s.motion);
    s.more |= part < 1.0;
    let shown = rect(r.x, if up { r.bottom() - mh * part } else { r.y }, mw, mh * part);
    s.float(shown, MENU);
    s.p.clip(shown);
    s.slab(shown, MENU, s.c.ground);
    s.inside = s.hear(r, Some(Act::Menu), number("menu"), Thing { role: Role::Menu, name: "Menu".into(), ..Thing::default() });
    for (i, text) in texts.iter().enumerate() {
        let line = rect(r.x + 4.0, r.y + 4.0 + tall * i as f32, mw - 8.0, tall);
        let on = menu.on == Some(i);
        if on {
            s.p.round(line, 14f32.min(tall / 2.0), s.c.hand);
        }
        let ink = if on { s.c.on } else { s.c.ink };
        let item = &menu.items[i];
        if item.apart {
            s.p.fill(rect(r.x + 16.0, line.y - 1.0, mw - 32.0, 2.0), s.c.rest);
        }
        if let Todo::Look(look) = item.todo {
            let dab = rect(r.x + 16.0, line.y + (tall - 22.0) / 2.0, 22.0, 22.0);
            s.p.round(rect(dab.x - 2.0, dab.y - 2.0, 26.0, 26.0), 9.0, s.c.paper);
            s.p.round(dab, 7.0, match look {
                Look::Night | Look::Dusk => Colours::look(look, false).ground,
                Look::LightSky | Look::LightField | Look::LightEvening => mix(Colours::look(look, false).hand, 0xFFFFFF, 0.55),
                look => Colours::look(look, false).band,
            });
            use crate::drawings::sign::*;
            let what = match look {
                Look::Windows => AS_WINDOWS,
                Look::Sky | Look::LightSky => SKY_LOOK,
                Look::Field | Look::LightField => FIELD_LOOK,
                Look::Evening | Look::LightEvening => EVENING_LOOK,
                Look::Night | Look::Dusk => NIGHT_LOOK,
            };
            s.sign(what, dab.x + 1.0, dab.y + 1.0, 20.0, false);
        }
        if let Some(drawing) = item.sign {
            let at = rect(r.x + 16.0, line.y + (tall - 22.0) / 2.0, 22.0, 22.0);
            if on {
                s.p.round(rect(at.x - 4.0, at.y - 4.0, 30.0, 30.0), 9.0, s.c.ground);
            }
            s.sign(drawing, at.x, at.y, 22.0, false);
        }
        s.p.write(text, r.x + 20.0 + dab, line.y + (tall - text.h) / 2.0, ink);
        if item.on {
            s.tick(r.right() - 36.0, line.y + (tall - 18.0) / 2.0, 18.0, if on { ink } else { s.c.hand });
        }
        s.spot(line, Act::Item(i));
        let name = if item.on { format!("{}, on", item.words) } else { item.words.clone() };
        s.hear(line, Some(Act::Item(i)), number(("line", &name)), Thing { role: Role::Line, name, count: Some((i + 1, texts.len())), ..Thing::default() });
    }
    s.inside = 0;
    s.p.unclip();
}

/// A question, or the twenty seconds in which new numbers of the graphics card have to be kept.
pub fn ask(s: &mut Scene, state: &State, w: f32, h: f32) {
    let (title, words, choices): (String, String, Vec<String>) = if let Some(trial) = &state.trial {
        let left = TRIAL.saturating_sub(trial.since.elapsed()).as_secs() + 1;
        let heat = state.seen.snap.card.and_then(|c| c.heat).map(|h| format!(" It is {h:.0} °C hot now.")).unwrap_or_default();
        ("Does the picture look right?".into(), format!("If you do nothing, the card goes back to how it was in {left} seconds.{heat}"), vec!["Keep it".into(), "Back to how it was".into()])
    } else if let Some(ask) = &state.ask {
        (ask.title.clone(), ask.words.clone(), ask.choices.iter().map(|c| c.0.clone()).collect())
    } else {
        return;
    };
    s.spots.clear();
    s.heard.clear();
    s.spot(rect(0.0, 0.0, w, h), Act::Talk);
    let wide_as = 560f32.min(w - 24.0);
    let inner = wide_as - 56.0;
    let (head, text) = (s.p.words(&wide(&title), BIG, Some((inner, 3))), s.p.words(&wide(&words), PLAIN, Some((inner, 8))));
    let mut lines = 1;
    let mut x = 0.0;
    for c in &choices {
        let one = s.plate_width(c, None);
        if x > 0.0 && x + one > inner {
            (lines, x) = (lines + 1, 0.0);
        }
        x += one + GAP;
    }
    let tall = 26.0 + head.h + 10.0 + text.h + 18.0 + TALL * lines as f32 + 20.0;
    let r = rect(((w - wide_as) / 2.0).round(), ((h - tall) / 2.0).max(8.0).round(), wide_as, tall);
    s.float(r, SHEET);
    s.slab(r, SHEET, s.c.ground);
    s.inside = s.hear(r, Some(Act::Talk), number("talk"), Thing { role: Role::Dialog, name: title, ..Thing::default() });
    s.p.write(&head, r.x + 28.0, r.y + 26.0, s.c.ink);
    let y = r.y + 26.0 + head.h + 10.0;
    s.p.write(&text, r.x + 28.0, y, s.c.ink);
    s.hear_words(rect(r.x + 28.0, y, text.w, text.h), &words);
    // The way out is the strong one.
    let last = choices.len() - 1;
    let buttons: Vec<_> = choices.into_iter().enumerate().map(|(n, c)| (c, None, Act::Choice(n), if state.trial.is_some() { n == 0 } else { n == last })).collect();
    s.flow(&buttons, r.x + 28.0, y + text.h + 18.0, r.right() - 28.0);
    s.inside = 0;
}

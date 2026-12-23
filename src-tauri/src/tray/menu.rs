//! What the menu says, in the languages of the web app and with its words.

use super::connection::{Activity, Run, POWER_OFF};

pub const OPEN: &str = "tray-open";
pub const QUIT: &str = "tray-quit";
const ACTIVITY: &str = "tray-activity:";

#[derive(Debug, Default, PartialEq)]
pub enum View {
    #[default]
    NoHub,
    Hub {
        name: String,
        status: Status,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Connecting,
    Away,
    SignIn,
    Connected { activities: Vec<Activity>, run: Run },
}

#[derive(Debug, PartialEq)]
pub enum Item {
    Note(String),
    Separator,
    Choice {
        id: String,
        text: String,
        ticked: bool,
    },
    Button {
        id: &'static str,
        text: &'static str,
    },
}

/// The activity, or [`POWER_OFF`], that an item of this id starts.
pub fn activity(id: &str) -> Option<&str> {
    id.strip_prefix(ACTIVITY)
}

pub fn items(view: &View, language: &str) -> Vec<Item> {
    let texts = Texts::of(language);
    let note = |text: &str| Item::Note(text.to_owned());
    let mut items = match view {
        View::NoHub => vec![note(texts.no_hub)],
        View::Hub { name, status } => {
            let mut items = vec![Item::Note(literal(name))];
            match status {
                Status::Connecting => items.push(note(texts.connecting)),
                Status::Away => items.push(note(texts.away)),
                Status::SignIn => items.push(note(texts.sign_in)),
                Status::Connected { activities, run } => {
                    match run {
                        Run::Starting => items.push(note(texts.starting)),
                        Run::Stopping => items.push(note(texts.stopping)),
                        Run::Settled(_) | Run::Unknown => {}
                    }
                    let choice = |id: &str, text| Item::Choice {
                        id: format!("{ACTIVITY}{id}"),
                        text,
                        ticked: matches!(run, Run::Settled(running) if running == id),
                    };
                    items.push(Item::Separator);
                    items.extend(
                        activities
                            .iter()
                            .map(|it| choice(&it.id, literal(&it.name))),
                    );
                    items.push(choice(POWER_OFF, texts.off.to_owned()));
                }
            }
            items
        }
    };
    items.extend([
        Item::Separator,
        Item::Button {
            id: OPEN,
            text: texts.open,
        },
        Item::Button {
            id: QUIT,
            text: texts.quit,
        },
    ]);
    items
}

/// A menu takes a single `&` for the mark of a shortcut.
fn literal(name: &str) -> String {
    name.replace('&', "&&")
}

struct Texts {
    no_hub: &'static str,
    connecting: &'static str,
    away: &'static str,
    sign_in: &'static str,
    starting: &'static str,
    stopping: &'static str,
    off: &'static str,
    open: &'static str,
    quit: &'static str,
}

impl Texts {
    /// `language` is the page's `lang`; English for one the web app does not have.
    fn of(language: &str) -> Self {
        match language {
            "de" => Self {
                no_hub: "Noch kein Hub",
                connecting: "Verbindung zum Hub…",
                away: "Der Hub antwortet nicht",
                sign_in: "Anmeldung nötig: Harmony-NG öffnen",
                starting: "Wird gestartet…",
                stopping: "Wird ausgeschaltet…",
                off: "Alles aus",
                open: "Harmony-NG öffnen",
                quit: "Beenden",
            },
            "es" => Self {
                no_hub: "Aún no hay Hub",
                connecting: "Conectando con el Hub…",
                away: "El Hub no responde",
                sign_in: "Hay que iniciar sesión: abre Harmony-NG",
                starting: "Iniciando…",
                stopping: "Apagando…",
                off: "Apagar todo",
                open: "Abrir Harmony-NG",
                quit: "Salir",
            },
            "fr" => Self {
                no_hub: "Aucun Hub pour l’instant",
                connecting: "Connexion au Hub…",
                away: "Le Hub ne répond pas",
                sign_in: "Connexion requise : ouvrez Harmony-NG",
                starting: "Démarrage…",
                stopping: "Extinction…",
                off: "Tout éteindre",
                open: "Ouvrir Harmony-NG",
                quit: "Quitter",
            },
            "it" => Self {
                no_hub: "Ancora nessun Hub",
                connecting: "Connessione all’Hub…",
                away: "L’Hub non risponde",
                sign_in: "Accesso richiesto: apri Harmony-NG",
                starting: "Avvio…",
                stopping: "Spegnimento…",
                off: "Spegni tutto",
                open: "Apri Harmony-NG",
                quit: "Esci",
            },
            "nl" => Self {
                no_hub: "Nog geen Hub",
                connecting: "Verbinden met de Hub…",
                away: "De Hub antwoordt niet",
                sign_in: "Aanmelden nodig: open Harmony-NG",
                starting: "Starten…",
                stopping: "Uitschakelen…",
                off: "Alles uit",
                open: "Harmony-NG openen",
                quit: "Afsluiten",
            },
            "nb" => Self {
                no_hub: "Ingen hub ennå",
                connecting: "Kobler til huben…",
                away: "Huben svarer ikke",
                sign_in: "Pålogging kreves: åpne Harmony-NG",
                starting: "Starter …",
                stopping: "Slår av …",
                off: "Slå av",
                open: "Åpne Harmony-NG",
                quit: "Avslutt",
            },
            "nn" => Self {
                no_hub: "Ingen hub enno",
                connecting: "Koplar til huben…",
                away: "Huben svarar ikkje",
                sign_in: "Pålogging krevst: opne Harmony-NG",
                starting: "Startar …",
                stopping: "Slår av …",
                off: "Slå av",
                open: "Opne Harmony-NG",
                quit: "Avslutt",
            },
            _ => Self {
                no_hub: "No Hub yet",
                connecting: "Connecting to the Hub…",
                away: "The Hub does not answer",
                sign_in: "Sign-in needed: open Harmony-NG",
                starting: "Starting…",
                stopping: "Turning off…",
                off: "Off",
                open: "Open Harmony-NG",
                quit: "Quit",
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One line for each item: `✓` before a ticked one, `○` before one that is not.
    fn lines(view: &View, language: &str) -> Vec<String> {
        items(view, language)
            .into_iter()
            .map(|item| match item {
                Item::Note(text) => text,
                Item::Separator => "-".into(),
                Item::Choice { text, ticked, .. } => {
                    format!("{} {text}", if ticked { "✓" } else { "○" })
                }
                Item::Button { text, .. } => format!("> {text}"),
            })
            .collect()
    }

    fn hub(status: Status) -> View {
        View::Hub {
            name: "Den".into(),
            status,
        }
    }

    fn connected(run: Run) -> View {
        let activities = [("1001", "Watch TV"), ("1002", "Film & Music")]
            .map(|(id, name)| Activity {
                id: id.into(),
                name: name.into(),
            })
            .into();
        hub(Status::Connected { activities, run })
    }

    const END: [&str; 3] = ["-", "> Open Harmony-NG", "> Quit"];

    #[test]
    fn the_running_activity_or_off_is_ticked() {
        for (running, ticks) in [("1001", ["✓", "○", "○"]), (POWER_OFF, ["○", "○", "✓"])]
        {
            let [tv, music, off] = ticks;
            assert_eq!(
                lines(&connected(Run::Settled(running.into())), "en"),
                [
                    vec!["Den", "-"],
                    vec![
                        &format!("{tv} Watch TV"),
                        &format!("{music} Film && Music"),
                        &format!("{off} Off"),
                    ],
                    END.into(),
                ]
                .concat()
            );
        }
    }

    #[test]
    fn nothing_is_ticked_during_a_change() {
        for (run, note) in [
            (Run::Starting, Some("Starting…")),
            (Run::Stopping, Some("Turning off…")),
            (Run::Unknown, None),
        ] {
            let lines = lines(&connected(run), "en");
            assert!(!lines.iter().any(|line| line.starts_with('✓')), "{lines:?}");
            assert_eq!(lines[1], note.unwrap_or("-"));
            assert!(lines.contains(&"○ Off".into()));
        }
    }

    #[test]
    fn without_the_hub_the_menu_says_why_and_offers_no_activity() {
        for (status, note) in [
            (Status::Connecting, "Connecting to the Hub…"),
            (Status::Away, "The Hub does not answer"),
            (Status::SignIn, "Sign-in needed: open Harmony-NG"),
        ] {
            let expected = [vec!["Den", note], END.into()].concat();
            assert_eq!(lines(&hub(status), "en"), expected);
        }
        let expected = [vec!["No Hub yet"], END.into()].concat();
        assert_eq!(lines(&View::NoHub, "en"), expected);
    }

    #[test]
    fn the_menu_speaks_the_language_of_the_page() {
        assert_eq!(lines(&hub(Status::Away), "fr")[1], "Le Hub ne répond pas");
        assert_eq!(
            lines(&hub(Status::Away), "pt")[1],
            "The Hub does not answer"
        );
    }

    #[test]
    fn a_choice_names_its_activity() {
        let ids: Vec<_> = items(&connected(Run::Unknown), "en")
            .iter()
            .filter_map(|item| match item {
                Item::Choice { id, .. } => Some(activity(id).unwrap().to_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(ids, ["1001", "1002", POWER_OFF]);
        assert_eq!(activity(QUIT), None);
    }
}

// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The texts of the screens, in French and in English. The spoken guidance comes from
//! roadtrip-core.

use roadtrip_core::Lang;

pub struct Texts {
    pub title: &'static str,
    pub welcome: &'static str,
    pub consent: &'static str,
    pub use_gps: &'static str,
    pub demo: &'static str,
    pub demo_note: &'static str,
    pub waiting_gps: &'static str,
    pub riding: &'static str,
    pub stopped: &'static str,
    pub sound_only: &'static str,
    pub where_others: &'static str,
    pub nobody: &'static str,
    pub passenger: &'static str,
    pub mode_auto: &'static str,
    pub hide: &'static str,
    pub hidden: &'static str,
    pub stop: &'static str,
    pub members: &'static str,
    pub position_hidden: &'static str,
    pub meeting_here: &'static str,
    pub meeting_label: &'static str,
    pub meeting_cancel: &'static str,
    pub region: &'static str,
    pub region_none: &'static str,
    pub region_help: &'static str,
    pub unverified: &'static str,
    pub no_node: &'static str,
    pub access_code: &'static str,
    pub connect: &'static str,
    pub group: &'static str,
    pub no_group: &'static str,
    pub join_first: &'static str,
}

const FR: Texts = Texts {
    title: "NodusRetis Roadtrip",
    welcome: "Roulez ensemble, gardez le contact avec le groupe.",
    consent: "Roadtrip utilise la position de cet appareil pour passer en mode route au-dessus de 10 km/h et pour guider vers les autres. La position reste sur l'appareil. Elle est partagée seulement avec les membres du groupe, et vous pouvez la masquer à tout moment.",
    use_gps: "Utiliser ma position",
    demo: "Démo : convoi simulé",
    demo_note: "Démo : trajet et motards simulés",
    waiting_gps: "En attente de la position…",
    riding: "En route",
    stopped: "À l'arrêt",
    sound_only: "Son seulement",
    where_others: "Où sont les autres ?",
    nobody: "Personne n'est encore visible.",
    passenger: "Passager",
    mode_auto: "Mode auto",
    hide: "Masquer ma position",
    hidden: "Position masquée",
    stop: "Arrêter",
    members: "Le groupe",
    position_hidden: "position masquée",
    meeting_here: "Rendez-vous ici",
    meeting_label: "Rendez-vous",
    meeting_cancel: "Annuler le rendez-vous",
    region: "Carte",
    region_none: "Aucune carte",
    region_help: "Choisissez le fichier .pmtiles de la région avant le départ. La carte marche ensuite sans réseau.",
    unverified: "non vérifié",
    no_node: "Page ouverte hors d'un nœud B2 : pas de groupe. La démo marche.",
    access_code: "Code d'accès de b2 web",
    connect: "Se connecter",
    group: "Groupe",
    no_group: "Aucun (rien n'est partagé)",
    join_first: "Rejoignez d'abord un canal du groupe dans NodusRetis.",
};

const EN: Texts = Texts {
    title: "NodusRetis Roadtrip",
    welcome: "Ride together, keep in touch with the group.",
    consent: "Roadtrip uses the position of this device to change to the riding mode above 10 km/h and to guide you to the others. The position stays on the device. Only the members of the group receive it, and you can hide it at any time.",
    use_gps: "Use my position",
    demo: "Demo: simulated convoy",
    demo_note: "Demo: simulated route and riders",
    waiting_gps: "Waiting for the position…",
    riding: "Riding",
    stopped: "Stopped",
    sound_only: "Sound only",
    where_others: "Where are the others?",
    nobody: "Nobody is visible yet.",
    passenger: "Passenger",
    mode_auto: "Auto mode",
    hide: "Hide my position",
    hidden: "Position hidden",
    stop: "Stop",
    members: "The group",
    position_hidden: "position hidden",
    meeting_here: "Meet here",
    meeting_label: "Meeting point",
    meeting_cancel: "Cancel the meeting point",
    region: "Map",
    region_none: "No map",
    region_help: "Choose the .pmtiles file of the region before you leave. The map then works without a network.",
    unverified: "not verified",
    no_node: "Page opened outside a B2 node: no group. The demo works.",
    access_code: "Access code of b2 web",
    connect: "Log in",
    group: "Group",
    no_group: "None (nothing is shared)",
    join_first: "First join a channel of the group in NodusRetis.",
};

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::Fr => &FR,
        Lang::En => &EN,
    }
}

/// « il y a 2 min » / « 2 min ago ».
pub fn age(lang: Lang, ms: u64) -> String {
    let s = ms / 1000;
    let value = if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min", s / 60)
    };
    match lang {
        Lang::Fr => format!("il y a {value}"),
        Lang::En => format!("{value} ago"),
    }
}

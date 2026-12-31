//! Bidirectional transport. Only the outward leg has a quest gate.
pub struct Route {
    pub name: &'static str,
    pub start: (u16, u16),
    pub end: (u16, u16),
    pub gate: Option<(u8, u8)>,
}
pub const BASE: u16 = 62200;
pub const ROUTES: &[Route] = &[
    Route {
        name: "Juna's cave",
        start: (3169, 3172),
        end: (3249, 9518),
        gate: None,
    },
    Route {
        name: "Trollheim pass",
        start: (2893, 3534),
        end: (2890, 3676),
        gate: Some((23, 100)),
    },
    Route {
        name: "Dorgesh-Kaan tunnel",
        start: (3211, 3217),
        end: (2716, 5329),
        gate: Some((30, 100)),
    },
    Route {
        name: "Morytania passage",
        start: (3403, 3487),
        end: (3427, 3485),
        gate: Some((204, 100)),
    },
    Route {
        name: "Pyramid tunnel",
        start: (3233, 2897),
        end: (3232, 9313),
        gate: Some((212, 100)),
    },
    Route {
        name: "Crash Island glider",
        start: (2478, 3482),
        end: (2893, 2724),
        gate: Some((48, 7)),
    },
    Route {
        name: "Ape Atoll boat",
        start: (2897, 2720),
        end: (2800, 2707),
        gate: Some((48, 8)),
    },
    Route {
        name: "Mort Myre trail",
        start: (3427, 3482),
        end: (3443, 3242),
        gate: Some((40, 100)),
    },
    Route {
        name: "Western pass trail",
        start: (2435, 3314),
        end: (2263, 3151),
        gate: Some((205, 2)),
    },
];
pub fn route(id: u16) -> Option<(&'static Route, bool)> {
    let index = id.checked_sub(BASE)?;
    Some((ROUTES.get(usize::from(index / 2))?, index % 2 == 1))
}

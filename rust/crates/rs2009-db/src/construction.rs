//! Durable house layout. A visit and its world coordinates are session-local.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Room {
    Garden,
    Parlour,
    Workshop,
    Chapel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Furniture {
    Portal,
    CrudeChair,
    WoodenChair,
    OakChair,
    Workbench,
    OakAltar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub room: Room,
    pub furniture: Option<Furniture>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct House {
    pub rooms: [Option<Cell>; 25],
}

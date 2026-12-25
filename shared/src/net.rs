use crate::vehicle::{Car, Input};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub enum ClientMsg {
    Inputs(Vec<(u32, Input)>),
    /// colour, livery, finish, wheels
    Design([u8; 4]),
    Traffic(u8),
    /// Host only.
    Start {
        bots: bool,
        level: usize,
    },
}

#[derive(Serialize, Deserialize)]
pub struct State {
    pub density: u8,
    pub racing: bool,
    pub race: u32,
    pub you: usize,
    /// Last input of yours the server has applied.
    pub ack: u32,
    pub time: f32,
    pub level: usize,
    pub bumps: crate::traffic::Bumps,
    pub finish: Vec<f32>,
    pub names: Vec<String>,
    pub designs: Vec<[u8; 4]>,
    pub cars: Vec<Car>,
}

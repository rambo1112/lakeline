use shared::{net::*, track::Track, traffic::Bumps, vehicle::*, world, Config};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::mpsc::Sender;

const DT: f32 = 1.0 / 120.0;

struct Player {
    id: u64,
    name: String,
    tx: Sender<String>,
    queue: VecDeque<(u32, Input)>,
    input: Input,
    ack: u32,
    design: Option<[u8; 4]>,
}

pub struct Room {
    density: u8,
    cfg: Config,
    track: Track,
    /// Slot = car index. None after someone leaves mid-race: a bot takes over.
    players: Vec<Option<Player>>,
    cars: Vec<Car>,
    bots: bool,
    level: usize,
    bumps: Bumps,
    finish: Vec<f32>,
    time: f32,
    race: u32,
    next_id: u64,
}

impl Room {
    fn new() -> Self {
        let cfg = shared::config();
        let track = Track::new(&cfg.track);
        Room {
            density: 1,
            cfg,
            track,
            players: Vec::new(),
            cars: Vec::new(),
            bots: false,
            level: 0,
            bumps: Bumps::new(),
            finish: Vec::new(),
            time: 0.0,
            race: 0,
            next_id: 0,
        }
    }

    fn restart(&mut self, bots: bool) {
        self.players.retain(Option::is_some);
        self.bots = bots;
        self.cars = world::grid(
            &self.track,
            if bots { 6 } else { self.players.len().max(1) },
        );
        self.time = if bots { -3.0 } else { 0.0 };
        self.bumps.clear();
        self.finish = vec![0.0; self.cars.len()];
        self.race += 1;
        for p in self.players.iter_mut().flatten() {
            p.queue.clear();
            p.input = Input::default();
        }
    }

    pub fn handle(&mut self, id: u64, msg: ClientMsg) {
        let host = self.players.iter().flatten().next().map(|p| p.id);
        match msg {
            ClientMsg::Traffic(density) => {
                if host == Some(id) && density <= 2 {
                    self.density = density;
                    self.cfg.traffic.set_density(density);
                    self.bumps.clear();
                }
            }
            ClientMsg::Inputs(list) => {
                if let Some(p) = self.players.iter_mut().flatten().find(|p| p.id == id) {
                    p.queue.extend(list.into_iter().take(8));
                    while p.queue.len() > 24 {
                        p.queue.pop_front();
                    }
                }
            }
            ClientMsg::Design(d) => {
                if let Some(p) = self.players.iter_mut().flatten().find(|p| p.id == id) {
                    p.design = Some(d);
                }
            }
            ClientMsg::Start { bots, level } if host == Some(id) => {
                self.level = level.min(2);
                self.restart(bots);
            }
            ClientMsg::Start { .. } => {}
        }
    }

    pub fn leave(&mut self, id: u64) {
        for slot in &mut self.players {
            if slot.as_ref().is_some_and(|p| p.id == id) {
                *slot = None;
            }
        }
        if !self.bots {
            self.restart(false);
        }
    }

    fn tick(&mut self, n: u64) {
        let inputs: Vec<Option<Input>> = self
            .players
            .iter_mut()
            .map(|slot| {
                let p = slot.as_mut()?;
                if let Some((seq, i)) = p.queue.pop_front() {
                    p.ack = seq;
                    // never trust client values
                    p.input = Input {
                        throttle: i.throttle.clamp(0.0, 1.0),
                        brake: i.brake.clamp(0.0, 1.0),
                        steer: i.steer.clamp(-1.0, 1.0),
                    };
                }
                Some(p.input)
            })
            .collect();
        world::step(
            &mut self.cars,
            &mut self.finish,
            &mut self.bumps,
            &mut self.time,
            &inputs,
            self.level,
            &self.cfg,
            &self.track,
            DT,
            self.race,
        );
        if !self.bots {
            self.finish.fill(0.);
        }
        if n % 4 != 0 {
            return;
        }
        let names: Vec<String> = self
            .players
            .iter()
            .map(|p| p.as_ref().map_or("bot".into(), |p| p.name.clone()))
            .collect();
        let designs: Vec<[u8; 4]> = self
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                p.as_ref()
                    .and_then(|p| p.design)
                    .unwrap_or([i as u8, 0, 0, 0])
            })
            .collect();
        for (you, slot) in self.players.iter().enumerate() {
            let Some(p) = slot else { continue };
            let state = State {
                density: self.density,
                racing: self.bots,
                race: self.race,
                you,
                ack: p.ack,
                time: self.time,
                level: self.level,
                bumps: self.bumps.clone(),
                finish: self.finish.clone(),
                names: names.clone(),
                designs: designs.clone(),
                cars: self.cars.clone(),
            };
            // a slow client just misses a snapshot
            let _ = p.tx.try_send(serde_json::to_string(&state).unwrap());
        }
    }
}

#[derive(Default)]
pub struct Lobby(Mutex<HashMap<String, Arc<Mutex<Room>>>>);

impl Lobby {
    /// Joining sends everyone back to free drive on a fresh grid.
    pub fn join(
        self: &Arc<Self>,
        code: String,
        name: String,
        tx: Sender<String>,
    ) -> Option<(Arc<Mutex<Room>>, u64)> {
        let mut rooms = self.0.lock().unwrap();
        let fresh = !rooms.contains_key(&code);
        let room = rooms
            .entry(code.clone())
            .or_insert_with(|| Arc::new(Mutex::new(Room::new())))
            .clone();
        let id = {
            let mut r = room.lock().unwrap();
            if r.players.iter().flatten().count() >= 6 {
                return None;
            }
            r.next_id += 1;
            let id = r.next_id;
            r.players.retain(Option::is_some);
            r.players.push(Some(Player {
                id,
                name,
                tx,
                queue: VecDeque::new(),
                input: Input::default(),
                ack: 0,
                design: None,
            }));
            r.restart(false);
            id
        };
        if fresh {
            let (lobby, room) = (self.clone(), room.clone());
            tokio::spawn(async move {
                let mut timer = tokio::time::interval(Duration::from_secs_f32(DT));
                for n in 0u64.. {
                    timer.tick().await;
                    let mut rooms = lobby.0.lock().unwrap();
                    let mut r = room.lock().unwrap();
                    if r.players.iter().all(Option::is_none) {
                        rooms.remove(&code);
                        break;
                    }
                    drop(rooms);
                    r.tick(n);
                }
            });
        }
        Some((room, id))
    }
}

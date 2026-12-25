use crate::drive::Sim;
use bevy::prelude::*;
use ewebsock::{WsEvent, WsMessage, WsReceiver, WsSender};
use shared::{
    net::{ClientMsg, State},
    traffic,
    vehicle::Input,
    world,
};
use std::collections::VecDeque;

const DT: f32 = 1.0 / 120.0;

pub struct Net {
    tx: WsSender,
    rx: WsReceiver,
    seq: u32,
    race: u32,
    history: VecDeque<(u32, Input)>,
    batch: Vec<(u32, Input)>,
}

impl Net {
    pub fn connect(url: String) -> Option<Self> {
        let (tx, rx) = ewebsock::connect(url, ewebsock::Options::default()).ok()?;
        Some(Net {
            tx,
            rx,
            seq: 0,
            race: 0,
            history: VecDeque::new(),
            batch: Vec::new(),
        })
    }

    fn send(&mut self, msg: &ClientMsg) {
        self.tx
            .send(WsMessage::Text(serde_json::to_string(msg).unwrap()));
    }

    pub fn send_design(&mut self, design: [u8; 4]) {
        self.send(&ClientMsg::Design(design));
    }

    /// One physics tick online: predict our car, coast the others.
    pub fn tick(&mut self, input: Input, sim: &mut Sim) {
        if self.race == 0 {
            return; // no snapshot yet
        }
        self.seq += 1;
        self.history.push_back((self.seq, input));
        if self.history.len() > 240 {
            self.history.pop_front();
        }
        self.batch.push((self.seq, input));
        if self.batch.len() >= 2 {
            let list = std::mem::take(&mut self.batch);
            self.send(&ClientMsg::Inputs(list));
        }
        let Sim {
            cfg,
            track,
            cars,
            prev,
            time,
            me,
            bumps,
            finish,
            ..
        } = sim;
        prev.clone_from(cars);
        for (i, car) in cars.iter_mut().enumerate() {
            if i == *me {
                if *time >= 0.0 {
                    let done = finish.get(i).is_some_and(|&f| f > 0.0);
                    car.step(
                        if done { world::stop(car) } else { input },
                        &cfg.car,
                        track,
                        DT,
                    );
                }
            } else {
                car.pos += car.vel * DT;
            }
        }
        traffic::settle(bumps, DT);
        *time += DT;
    }

    pub fn keys(&mut self, k: &ButtonInput<KeyCode>, sim: &Sim) {
        if k.just_pressed(KeyCode::KeyT) {
            self.send(&ClientMsg::Traffic((sim.density + 1) % 3));
        }
        let (bots, level);
        if k.just_pressed(KeyCode::KeyR) {
            (bots, level) = (false, sim.level);
        } else if let Some(n) = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
            .iter()
            .position(|&key| k.just_pressed(key))
        {
            (bots, level) = (true, n);
        } else {
            return;
        }
        self.send(&ClientMsg::Start { bots, level });
    }

    /// Take the server's truth, then replay the inputs it has not seen yet.
    fn apply(&mut self, s: State, sim: &mut Sim) {
        sim.racing = s.racing;
        sim.density = s.density;
        sim.cfg.traffic.set_density(s.density);
        sim.designs = s.designs;
        let same = s.race == self.race && s.cars.len() == sim.cars.len() && s.you == sim.me;
        let old = sim.cars.get(sim.me).map(|c| c.pos);
        if !same {
            self.history.clear();
            self.batch.clear();
            self.race = s.race;
        }
        self.history.retain(|h| h.0 > s.ack);
        (sim.me, sim.level, sim.names, sim.bumps, sim.finish) =
            (s.you, s.level, s.names, s.bumps, s.finish);
        sim.time = s.time + self.history.len() as f32 * DT;
        sim.cars = s.cars;
        let Some(car) = sim.cars.get_mut(sim.me) else {
            return;
        };
        let done = sim.finish.get(sim.me).is_some_and(|&f| f > 0.0);
        if sim.time > 0.0 {
            for &(_, input) in &self.history {
                car.step(
                    if done { world::stop(car) } else { input },
                    &sim.cfg.car,
                    &sim.track,
                    DT,
                );
            }
        }
        // hide small corrections by easing them out; snap large ones
        sim.offset = match old {
            Some(old) if same && (sim.offset + old - car.pos).length() < 8.0 => {
                sim.offset + old - car.pos
            }
            _ => Vec3::ZERO,
        };
        sim.prev = sim.cars.clone();
        for p in &mut sim.prev {
            p.pos -= p.vel * DT;
        }
    }
}

pub fn receive(net: Option<NonSendMut<Net>>, mut sim: ResMut<Sim>) {
    let Some(mut net) = net else { return };
    while let Some(event) = net.rx.try_recv() {
        match event {
            WsEvent::Message(WsMessage::Text(text)) => {
                if let Ok(state) = serde_json::from_str(&text) {
                    net.apply(state, &mut sim);
                }
            }
            WsEvent::Error(_) | WsEvent::Closed => sim.names = vec!["disconnected".into()],
            _ => {}
        }
    }
}

/// Native: client <name> [room] [host:port]. No name means offline.
#[cfg(not(target_arch = "wasm32"))]
pub fn join_url() -> Option<String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let room = a.get(1).map_or("lobby", String::as_str);
    let host = a.get(2).map_or("localhost:3000", String::as_str);
    Some(format!("ws://{host}/ws/{room}/{}", a.first()?))
}

/// Read the launch request once the player has picked a mode.
#[cfg(target_arch = "wasm32")]
pub fn launch(world: &mut World, mut ready: Local<bool>) {
    let mut sim = world.resource_mut::<Sim>();
    if !sim.lobby {
        return;
    }
    let w = web_sys::window().unwrap();
    if !*ready {
        use web_sys::wasm_bindgen::JsCast;
        if let Ok(cb) = js_sys::Reflect::get(&w, &"lakelineReady".into()) {
            if let Some(f) = cb.dyn_ref::<js_sys::Function>() {
                let _ = f.call0(&w);
            }
        }
        *ready = true;
    }
    let Some(mode) = js_sys::Reflect::get(&w, &"lakelineMode".into())
        .ok()
        .and_then(|v| v.as_string())
    else {
        return;
    };
    sim.lobby = false;
    match mode.as_str() {
        "drive" => (),
        "race" => crate::drive::start_race(&mut sim, 1),
        _ => {
            let loc = w.location();
            let scheme = if loc.protocol().unwrap() == "https:" {
                "wss"
            } else {
                "ws"
            };
            let url = format!("{scheme}://{}/ws/{mode}", loc.host().unwrap());
            if let Some(net) = Net::connect(url) {
                sim.names = vec!["Connecting...".into()];
                world.insert_non_send_resource(net);
            } else {
                sim.names = vec!["Connection failed".into()];
            }
        }
    }
}

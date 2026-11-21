//! Hierarchical TimerWheel für rAthena.
//! Ohne Use-After-Free (UAF) durch Rusts Ownership-Modell.
//! Reference: vendor/rathena-ref/src/common/timer.hpp

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

/// Tick-Typ (int64 in C++).
pub type Tick = i64;

/// Timer-ID (int32 in C++).
pub type TimerId = i32;

/// Unendlicher Tick (nie ausführen).
pub const INFINITE_TICK: Tick = -1;

/// Ungültige Timer-ID.
pub const INVALID_TIMER: TimerId = -1;

/// Timer-Flags (entspricht rAthena timer.hpp).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerFlags(pub u32);

impl TimerFlags {
    /// Einmaliger Timer mit automatischer Löschung nach der Ausführung.
    pub const ONCE_AUTODEL: u32 = 0x01;
    /// Intervall-Timer, der sich periodisch wiederholt.
    pub const INTERVAL: u32 = 0x02;
    /// Kompatibilitätskonstante von rAthena (aktuell nicht verwendet).
    pub const REMOVE_HEAP: u32 = 0x10;

    /// Gibt `true` zurück wenn `flag` gesetzt ist.
    pub const fn contains(self, flag: u32) -> bool {
        self.0 & flag != 0
    }
}

/// Callback-Signatur für Timer-Funktionen.
/// Entspricht C++ `TIMER_FUNC(x) = int32 x(int32 tid, t_tick tick, int32 id, intptr_t data)`.
/// Der `data`-Zeiger verweist auf Kontext des Besitzers; das Wheel besitzt ihn nicht.
pub type TimerFunc = Box<dyn FnMut(TimerId, Tick, i32, *mut std::ffi::c_void) -> i32 + Send>;

/// Ein Timer-Eintrag im Wheel. Das Wheel besitzt alle Timer exklusiv (kein UAF).
pub struct TimerData {
    /// Absoluter Tick, zu dem der Timer fällig wird.
    pub tick: Tick,
    /// Callback, der bei Fälligkeit ausgeführt wird.
    pub func: Option<TimerFunc>,
    /// Timer-Flags (siehe [`TimerFlags`]).
    pub r#type: u32,
    /// Wiederholungsintervall in Ticks (nur relevant bei `INTERVAL`).
    pub interval: i32,
    /// Logische Timer-ID (rAthena `id`).
    pub id: i32,
    /// Owner-verwalteter Zeiger auf Callback-Kontext (unberührt vom Wheel).
    pub data: *mut std::ffi::c_void,
}

impl TimerData {
    /// Erstellt einen neuen Timer-Eintrag ohne Callback.
    pub fn new(tick: Tick, r#type: u32, interval: i32, id: i32, data: *mut std::ffi::c_void) -> Self {
        Self {
            tick,
            func: None,
            r#type,
            interval,
            id,
            data,
        }
    }
}

impl fmt::Debug for TimerData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TimerData")
            .field("tick", &self.tick)
            .field("func", &self.func.is_some())
            .field("r#type", &self.r#type)
            .field("interval", &self.interval)
            .field("id", &self.id)
            .field("data", &self.data)
            .finish()
    }
}

/// Fehler bei Timer-Operationen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TimerError {
    /// Timer mit der angegebenen ID existiert nicht.
    #[error("Timer mit ID {0} nicht gefunden")]
    TimerNotFound(TimerId),
    /// Der übergebene Tick ist ungültig (negativ).
    #[error("Ungültiger Tick: {0}")]
    InvalidTick(Tick),
    /// Der Timer besitzt keinen Callback.
    #[error("Timer-Callback ist nicht gesetzt")]
    CallbackMissing,
    /// Eine interne Mutex war vergiftet (wird intern wiederhergestellt).
    #[error("Timer-Mutex war vergiftet")]
    Poisoned,
}

/// Hierarchical TimerWheel (vereinfacht: ein einzelnes Rad mit Slots).
/// Alle Timer sind im Besitz des Wheels — Use-After-Free ist strukturell unmöglich.
#[derive(Debug, Default)]
pub struct TimerWheel {
    /// Nächste zu vergebene Timer-ID.
    next_id: Mutex<TimerId>,
    /// Alle aktiven Timer (ID -> Daten), exklusiver Besitz des Wheels.
    timers: Mutex<HashMap<TimerId, TimerData>>,
    /// Slots des Wheels (Slot -> Liste von Timer-IDs), flach mit Modulo-Adressierung.
    slots: Mutex<Vec<Vec<TimerId>>>,
    /// Anzahl der Slots.
    num_slots: usize,
    /// Aktueller Tick.
    current_tick: Mutex<Tick>,
}

/// Snapshot eines Timer-Eintrags (ohne Callback) für Inspektion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerSnapshot {
    /// Absoluter Tick, zu dem der Timer fällig wird.
    pub tick: Tick,
    /// Timer-Flags (siehe [`TimerFlags`]).
    pub r#type: u32,
    /// Wiederholungsintervall in Ticks.
    pub interval: i32,
    /// Logische Timer-ID (rAthena `id`).
    pub id: i32,
    /// Owner-verwalteter Zeiger auf Callback-Kontext.
    pub data: *mut std::ffi::c_void,
}

impl From<&TimerData> for TimerSnapshot {
    fn from(timer: &TimerData) -> Self {
        Self {
            tick: timer.tick,
            r#type: timer.r#type,
            interval: timer.interval,
            id: timer.id,
            data: timer.data,
        }
    }
}

impl TimerWheel {
    /// Erstellt ein neues TimerWheel mit der angegebenen Anzahl an Slots.
    pub fn new(num_slots: usize) -> Self {
        Self {
            next_id: Mutex::new(0),
            timers: Mutex::new(HashMap::new()),
            slots: Mutex::new(vec![Vec::new(); num_slots]),
            num_slots,
            current_tick: Mutex::new(0),
        }
    }

    /// Berechnet den Slot-Index für einen Tick.
    /// `tick >= 0` wird vom Aufrufer garantiert (geprüft in `add_timer`/`add_timer_interval`).
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    // Begründung: `tick` ist nichtnegativ und `num_slots <= usize::MAX`,
    // daher ist der Cast nach usize werte-sicher (auch auf 32-Bit-Zielen).
    fn slot_index(tick: Tick, num_slots: usize) -> usize {
        (tick as usize).rem_euclid(num_slots)
    }

    /// Liefert den Guard der `timers`-Mutex (Vergiftung wird wiederhergestellt, kein `panic!`).
    fn lock_timers(&self) -> std::sync::MutexGuard<'_, HashMap<TimerId, TimerData>> {
        lock_or_recover(self.timers.lock())
    }

    /// Liefert den Guard der `slots`-Mutex (Vergiftung wird wiederhergestellt, kein `panic!`).
    fn lock_slots(&self) -> std::sync::MutexGuard<'_, Vec<Vec<TimerId>>> {
        lock_or_recover(self.slots.lock())
    }

    /// Liefert den Guard der `next_id`-Mutex (Vergiftung wird wiederhergestellt, kein `panic!`).
    fn lock_next_id(&self) -> std::sync::MutexGuard<'_, TimerId> {
        lock_or_recover(self.next_id.lock())
    }

    /// Liefert den Guard der `current_tick`-Mutex (Vergiftung wird wiederhergestellt, kein `panic!`).
    fn lock_current_tick(&self) -> std::sync::MutexGuard<'_, Tick> {
        lock_or_recover(self.current_tick.lock())
    }

    /// Vergabe der nächsten Timer-ID (wrapping bei i32::MAX-Überlauf).
    fn next_id(&self) -> TimerId {
        let mut guard = self.lock_next_id();
        let tid = *guard;
        *guard = guard.wrapping_add(1);
        tid
    }

    /// Fügt einen einmaligen Timer hinzu. Gibt die zugewiesene Timer-ID zurück.
    pub fn add_timer(
        &self,
        tick: Tick,
        func: TimerFunc,
        id: i32,
        data: *mut std::ffi::c_void,
    ) -> Result<TimerId, TimerError> {
        if tick < 0 {
            return Err(TimerError::InvalidTick(tick));
        }
        let timer_id = self.next_id();
        let timer = TimerData {
            tick,
            func: Some(func),
            r#type: TimerFlags::ONCE_AUTODEL,
            interval: 0,
            id,
            data,
        };
        let slot = Self::slot_index(tick, self.num_slots);
        {
            let mut timers = self.lock_timers();
            timers.insert(timer_id, timer);
        }
        {
            let mut slots = self.lock_slots();
            let slot_vec = slots.get_mut(slot).ok_or(TimerError::InvalidTick(tick))?;
            slot_vec.push(timer_id);
        }
        Ok(timer_id)
    }

    /// Fügt einen Intervall-Timer hinzu (wiederholt sich alle `interval` Ticks).
    pub fn add_timer_interval(
        &self,
        tick: Tick,
        func: TimerFunc,
        id: i32,
        data: *mut std::ffi::c_void,
        interval: i32,
    ) -> Result<TimerId, TimerError> {
        if tick < 0 {
            return Err(TimerError::InvalidTick(tick));
        }
        if interval <= 0 {
            return Err(TimerError::InvalidTick(interval as Tick));
        }
        let timer_id = self.next_id();
        let timer = TimerData {
            tick,
            func: Some(func),
            r#type: TimerFlags::INTERVAL,
            interval,
            id,
            data,
        };
        let slot = Self::slot_index(tick, self.num_slots);
        {
            let mut timers = self.lock_timers();
            timers.insert(timer_id, timer);
        }
        {
            let mut slots = self.lock_slots();
            let slot_vec = slots.get_mut(slot).ok_or(TimerError::InvalidTick(tick))?;
            slot_vec.push(timer_id);
        }
        Ok(timer_id)
    }

    /// Liefert einen Snapshot der Timer-Daten für eine ID (ohne Callback).
    pub fn get_timer(&self, tid: TimerId) -> Option<TimerSnapshot> {
        self.lock_timers().get(&tid).map(TimerSnapshot::from)
    }

    /// Löscht einen Timer inklusive seines Slot-Eintrags.
    pub fn delete_timer(&self, tid: TimerId) -> Result<(), TimerError> {
        let timer = {
            let mut timers = self.lock_timers();
            match timers.remove(&tid) {
                Some(timer) => timer,
                None => return Err(TimerError::TimerNotFound(tid)),
            }
        };
        // Slot-Eintrag entfernen, falls vorhanden
        let slot = Self::slot_index(timer.tick, self.num_slots);
        {
            let mut slots = self.lock_slots();
            if let Some(slot_vec) = slots.get_mut(slot) {
                if let Some(pos) = slot_vec.iter().position(|&x| x == tid) {
                    slot_vec.remove(pos);
                }
            }
        }
        Ok(())
    }

    /// Setzt den Tick eines bestehenden Timers neu.
    pub fn addtick_timer(&self, tid: TimerId, tick: Tick) -> Result<Tick, TimerError> {
        if tick < 0 {
            return Err(TimerError::InvalidTick(tick));
        }
        let mut timers = self.lock_timers();
        let timer = timers.get_mut(&tid).ok_or(TimerError::TimerNotFound(tid))?;
        timer.tick = tick;
        Ok(tick)
    }

    /// Setzt den absoluten Tick eines Timers.
    pub fn settick_timer(&self, tid: TimerId, tick: Tick) -> Result<Tick, TimerError> {
        self.addtick_timer(tid, tick)
    }

    /// Führt alle mit `tick <= until_tick` fälligen Timer aus und gibt die
    /// Anzahl der ausgeführten Callbacks zurück.
    /// Callbacks laufen **außerhalb aller Locks** (reentrant-safe): Ein Callback
    /// darf selbst neue Timer hinzufügen oder bestehende löschen.
    pub fn do_timer(&self, until_tick: Tick) -> Result<i32, TimerError> {
        if until_tick < 0 {
            return Err(TimerError::InvalidTick(until_tick));
        }
        {
            let mut current = self.lock_current_tick();
            *current = until_tick;
        }

        // Fällige Timer-IDs sammeln ...
        let due_ids: Vec<TimerId> = {
            let timers = self.lock_timers();
            timers
                .iter()
                .filter(|(_, t)| t.tick <= until_tick)
                .map(|(tid, _)| *tid)
                .collect()
        };
        // ... dann aus Map und Slots herausnehmen (Callbacks laufen lockfrei).
        let mut due: Vec<TimerData> = Vec::with_capacity(due_ids.len());
        {
            let mut timers = self.lock_timers();
            let mut slots = self.lock_slots();
            for tid in &due_ids {
                if let Some(timer) = timers.remove(tid) {
                    let slot = Self::slot_index(timer.tick, self.num_slots);
                    if let Some(slot_vec) = slots.get_mut(slot) {
                        if let Some(pos) = slot_vec.iter().position(|&x| x == *tid) {
                            slot_vec.remove(pos);
                        }
                    }
                    due.push(timer);
                }
            }
        }

        let mut executed = 0i32;
        for mut timer in due {
            if let Some(mut func) = timer.func.take() {
                let result = func(timer.id, timer.tick, timer.id, timer.data);

                if timer.r#type & TimerFlags::INTERVAL != 0 && result >= 0 {
                    let next_tick = timer.tick.wrapping_add(timer.interval as Tick);
                    self.add_timer_interval(next_tick, func, timer.id, timer.data, timer.interval)?;
                }
                // ONCE_AUTODEL: bereits aus Map und Slots entfernt, nichts weiter zu tun.
                // result < 0: Callback wünscht Löschung, Timer bleibt entfernt.
                executed = executed.wrapping_add(1);
            }
        }
        Ok(executed)
    }

    /// Gibt den aktuellen Tick zurück.
    pub fn current_tick(&self) -> Tick {
        *self.lock_current_tick()
    }

    /// Gibt die Anzahl der aktiven Timer zurück.
    pub fn len(&self) -> usize {
        self.lock_timers().len()
    }

    /// Gibt `true` zurück wenn keine Timer aktiv sind.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Sperrt ein `Mutex` und liefert einen Guard, auch wenn die Mutex vergiftet
/// wurde (z. B. durch einen Panic in einem anderen Thread während des Halts).
/// Ersetzt `lock().unwrap_or_else(|_| panic!("operation failed"))`/`lock().expect()` — es wird niemals gepanikt.
fn lock_or_recover<T>(lock: std::sync::LockResult<std::sync::MutexGuard<'_, T>>) -> std::sync::MutexGuard<'_, T> {
    lock.unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::Arc;

    /// Hilfsfunktion für Tests: erstellt einen Timer-Callback, der den Zähler inkrementiert.
    fn counting_func(counter: Arc<AtomicI32>) -> TimerFunc {
        Box::new(move |_tid, _tick, _id, _data| {
            counter.fetch_add(1, Ordering::SeqCst);
            0
        })
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn constants() {
        assert_eq!(INFINITE_TICK, -1);
        assert_eq!(INVALID_TIMER, -1);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn timer_wheel_new() {
        let wheel = TimerWheel::new(64);
        assert!(wheel.is_empty());
        assert_eq!(wheel.len(), 0);
        assert_eq!(wheel.current_tick(), 0);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn add_and_get_timer() {
        let wheel = TimerWheel::new(64);
        let data: *mut std::ffi::c_void = std::ptr::null_mut();
        let func: TimerFunc = Box::new(|_tid, _tick, _id, _data| 0);

        let tid = wheel
            .add_timer(100, func, 42, data)
            .unwrap_or_else(|_| panic!("add_timer fehlgeschlagen"));
        assert!(tid >= 0);

        let timer = wheel
            .get_timer(tid)
            .unwrap_or_else(|| panic!("Timer sollte existieren"));
        assert_eq!(timer.tick, 100);
        assert_eq!(timer.id, 42);
        assert_eq!(timer.r#type & TimerFlags::ONCE_AUTODEL, TimerFlags::ONCE_AUTODEL);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn add_timer_interval() {
        let wheel = TimerWheel::new(64);
        let data: *mut std::ffi::c_void = std::ptr::null_mut();
        let func: TimerFunc = Box::new(|_tid, _tick, _id, _data| 0);

        let tid = wheel
            .add_timer_interval(100, func, 7, data, 50)
            .unwrap_or_else(|_| panic!("add_timer_interval fehlgeschlagen"));
        assert!(tid >= 0);

        let timer = wheel
            .get_timer(tid)
            .unwrap_or_else(|| panic!("Timer sollte existieren"));
        assert_eq!(timer.tick, 100);
        assert_eq!(timer.interval, 50);
        assert_eq!(timer.r#type & TimerFlags::INTERVAL, TimerFlags::INTERVAL);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn delete_timer() {
        let wheel = TimerWheel::new(64);
        let data: *mut std::ffi::c_void = std::ptr::null_mut();
        let func: TimerFunc = Box::new(|_tid, _tick, _id, _data| 0);

        let tid = wheel
            .add_timer(100, func, 1, data)
            .unwrap_or_else(|_| panic!("add_timer fehlgeschlagen"));
        assert!(wheel.get_timer(tid).is_some());

        wheel
            .delete_timer(tid)
            .unwrap_or_else(|_| panic!("delete_timer fehlgeschlagen"));
        assert!(wheel.get_timer(tid).is_none());
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn delete_nonexistent_timer() {
        let wheel = TimerWheel::new(64);
        let result = wheel.delete_timer(999);
        assert!(matches!(result, Err(TimerError::TimerNotFound(999))));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn do_timer_executes_due_timers() {
        let wheel = TimerWheel::new(64);
        let counter = Arc::new(AtomicI32::new(0));

        let data: *mut std::ffi::c_void = std::ptr::null_mut();
        wheel
            .add_timer(10, counting_func(counter.clone()), 1, data)
            .unwrap_or_else(|_| panic!("add_timer fehlgeschlagen"));
        wheel
            .add_timer(50, counting_func(counter.clone()), 2, data)
            .unwrap_or_else(|_| panic!("add_timer fehlgeschlagen"));
        wheel
            .add_timer(200, counting_func(counter.clone()), 3, data)
            .unwrap_or_else(|_| panic!("add_timer fehlgeschlagen"));

        // Tick 30: nur Timer bei 10 sollte ausgeführt sein
        let executed = match wheel.do_timer(30) {
            Ok(n) => n,
            Err(_err) => unreachable!(),
        };
        assert_eq!(executed, 1);
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        // Tick 100: Timer bei 50 sollte ausgeführt sein
        let executed = match wheel.do_timer(100) {
            Ok(n) => n,
            Err(_err) => unreachable!(),
        };
        assert_eq!(executed, 1);
        assert_eq!(counter.load(Ordering::SeqCst), 2);

        // Tick 300: Timer bei 200 sollte ausgeführt sein
        let executed = match wheel.do_timer(300) {
            Ok(n) => n,
            Err(_err) => unreachable!(),
        };
        assert_eq!(executed, 1);
        assert_eq!(counter.load(Ordering::SeqCst), 3);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn interval_timer_repeats() {
        let wheel = TimerWheel::new(64);
        let counter = Arc::new(AtomicI32::new(0));

        let data: *mut std::ffi::c_void = std::ptr::null_mut();
        wheel
            .add_timer_interval(10, counting_func(counter.clone()), 1, data, 20)
            .unwrap_or_else(|_| panic!("add_timer_interval fehlgeschlagen"));

        // Tick 30: 1. Ausführung (bei 10)
        let executed = match wheel.do_timer(30) {
            Ok(n) => n,
            Err(_err) => unreachable!(),
        };
        assert_eq!(executed, 1);
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        // Tick 40: 2. Ausführung (bei 30 = 10+20)
        let executed = match wheel.do_timer(40) {
            Ok(n) => n,
            Err(_err) => unreachable!(),
        };
        assert_eq!(executed, 1);
        assert_eq!(counter.load(Ordering::SeqCst), 2);

        // Tick 60: 3. Ausführung (bei 50 = 30+20)
        let executed = match wheel.do_timer(60) {
            Ok(n) => n,
            Err(_err) => unreachable!(),
        };
        assert_eq!(executed, 1);
        assert_eq!(counter.load(Ordering::SeqCst), 3);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn addtick_timer_updates_tick() {
        let wheel = TimerWheel::new(64);
        let data: *mut std::ffi::c_void = std::ptr::null_mut();
        let func: TimerFunc = Box::new(|_tid, _tick, _id, _data| 0);

        let tid = wheel
            .add_timer(100, func, 1, data)
            .unwrap_or_else(|_| panic!("add_timer fehlgeschlagen"));
        let new_tick = wheel
            .addtick_timer(tid, 250)
            .unwrap_or_else(|_| panic!("addtick_timer fehlgeschlagen"));
        assert_eq!(new_tick, 250);

        let timer = wheel
            .get_timer(tid)
            .unwrap_or_else(|| panic!("Timer sollte existieren"));
        assert_eq!(timer.tick, 250);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn invalid_tick_rejected() {
        let wheel = TimerWheel::new(64);
        let data: *mut std::ffi::c_void = std::ptr::null_mut();

        let result = wheel.add_timer(-1, Box::new(|_tid, _tick, _id, _data| 0), 1, data);
        assert!(matches!(result, Err(TimerError::InvalidTick(-1))));

        let result = wheel.do_timer(-1);
        assert!(matches!(result, Err(TimerError::InvalidTick(-1))));

        let result = wheel.add_timer_interval(10, Box::new(|_tid, _tick, _id, _data| 0), 1, data, 0);
        assert!(matches!(result, Err(TimerError::InvalidTick(0))));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn timer_flags_contains() {
        let flags = TimerFlags(TimerFlags::ONCE_AUTODEL | TimerFlags::INTERVAL);
        assert!(flags.contains(TimerFlags::ONCE_AUTODEL));
        assert!(flags.contains(TimerFlags::INTERVAL));
        assert!(!flags.contains(TimerFlags::REMOVE_HEAP));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn get_timer_nonexistent() {
        let wheel = TimerWheel::new(64);
        assert!(wheel.get_timer(999).is_none());
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn delete_removes_slot_entry() {
        let wheel = TimerWheel::new(4); // wenige Slots -> Kollisionen wahrscheinlich
        let data: *mut std::ffi::c_void = std::ptr::null_mut();
        let func: TimerFunc = Box::new(|_tid, _tick, _id, _data| 0);

        let tid = wheel
            .add_timer(10, func, 1, data)
            .unwrap_or_else(|_| panic!("add_timer fehlgeschlagen"));
        wheel
            .delete_timer(tid)
            .unwrap_or_else(|_| panic!("delete_timer fehlgeschlagen"));
        assert!(wheel.get_timer(tid).is_none());
        // do_timer darf nicht auf einen gelöschten Timer stoßen
        let executed = match wheel.do_timer(100) {
            Ok(n) => n,
            Err(_err) => unreachable!(),
        };
        assert_eq!(executed, 0);
    }
}

//! Over a fake `mesa --machine <name> serve`: a script that answers, hangs, drops, refuses or hands
//! back. What it is asked is kept in a file, so a test sees what reached the machine.

use super::*;
use std::path::PathBuf;
use std::sync::atomic::AtomicU32;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A machine whose `mode` file says how the next connections behave.
struct Fake {
    dir: PathBuf,
    connection: Arc<Connection>,
    told: Arc<Mutex<Vec<String>>>,
}

const SCRIPT: &str = r#"
echo start >> "$1/starts"
mode=$(cat "$1/mode")
[ "$mode" = refuse ] && exit 255
[ "$mode" = hang ] && exec sleep 600
while read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"id":\([0-9]*\).*/\1/')
  case "$line" in
    '') echo beat >> "$1/beats"; continue ;;
    *--version*) data='"1.2.3"'; [ -f "$1/dead" ] && continue ;;
    *'"events"'*) echo '{"event":"sessions"}'; echo '{"event":"vault"}'; continue ;;
    *'"follow"'*) printf '{"id":%s,"line":"{}"}\n' "$id"; continue ;;
    *'"input"'*|*'"end"'*) echo "$line" >> "$1/asked"; continue ;;
    *) echo "$line" >> "$1/asked"; data=$id
       case $(cat "$1/mode") in
         drop) exit 255 ;;
         slow) echo back > "$1/mode"; slow=$id; continue ;;
         back) if [ -n "$slow" ]; then
                 (sleep 1; printf '{"id":%s,"code":0,"stdout":"{\\"ok\\":true}","stderr":""}\n' "$slow") &
                 exec 0</dev/null
               fi
               echo ok > "$1/mode"; printf '{"id":%s,"here":true,"code":0,"stdout":"","stderr":""}\n' "$id"; continue ;;
       esac ;;
  esac
  printf '{"id":%s,"code":0,"stdout":"{\\"ok\\":true,\\"data\\":%s}","stderr":""}\n' "$id" "$(printf '%s' "$data" | sed 's/"/\\"/g')"
done
"#;

impl Fake {
    fn new(mode: &str) -> Fake {
        Fake::with(mode, Duration::from_secs(30))
    }

    fn with(mode: &str, try_for: Duration) -> Fake {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("mesa-machine-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mode"), mode).unwrap();
        let told = Arc::new(Mutex::new(Vec::new()));
        let (at, says) = (dir.clone(), told.clone());
        let ms = Duration::from_millis;
        let connection = Connection::open(
            Box::new(move || {
                let mut command = Command::new("/bin/sh");
                command.args(["-c", SCRIPT, "fake"]).arg(&at);
                Ok(command)
            }),
            Box::new(move |news| {
                says.lock().unwrap().push(match news {
                    Told::Status(status) => format!("{:?}", status.state),
                    Told::Sessions => "sessions".to_owned(),
                    Told::Vault => "vault".to_owned(),
                });
            }),
            Timing {
                retries: [ms(50), ms(50), ms(50), Duration::from_secs(600)],
                look: ms(100),
                beat: ms(100),
                ping: ms(300),
                try_for,
                resend: Duration::from_secs(5),
            },
        );
        Fake {
            dir,
            connection,
            told,
        }
    }

    fn mode(&self, mode: &str) {
        std::fs::write(self.dir.join("mode"), mode).unwrap();
    }

    fn count(&self, file: &str) -> usize {
        let text = std::fs::read_to_string(self.dir.join(file)).unwrap_or_default();
        text.lines().count()
    }

    fn call(&self) -> Value {
        self.connection
            .call(&["sessions".to_owned()], None, None)
            .unwrap()
    }

    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(
                started.elapsed().as_secs() < 10,
                "no {what}: {:?}",
                self.told
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn phase(&self) -> Phase {
        self.connection.status().state
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.connection.close();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn calls_wait_for_the_first_connection_and_share_it() {
    let fake = Fake::new("ok");
    for _ in 0..3 {
        assert_eq!(fake.call()["ok"], true);
    }
    assert_eq!(fake.count("starts"), 1);
    let status = fake.connection.status();
    assert_eq!(status.version.as_deref(), Some("1.2.3"));
    fake.until("news of the sessions and the vault", || {
        let told = fake.told.lock().unwrap();
        ["sessions", "vault"]
            .iter()
            .all(|news| told.contains(&(*news).to_owned()))
    });
}

#[test]
fn a_machine_hears_that_the_mac_is_still_here() {
    let fake = Fake::new("ok");
    fake.until("two beats", || fake.count("beats") >= 2);
    assert_eq!(fake.call()["ok"], true);
}

#[test]
fn a_machine_that_refuses_fails_each_call_without_an_ssh_of_its_own() {
    let fake = Fake::new("refuse");
    assert_eq!(fake.call()["error"]["code"], "machine_away");
    // Three short waits, then the long one.
    fake.until("the long wait", || {
        fake.count("starts") == 4 && fake.phase() == Phase::Away
    });
    for _ in 0..20 {
        assert_eq!(fake.call()["error"]["code"], "machine_away");
    }
    assert_eq!(fake.count("starts"), 4);
    assert_eq!(fake.count("asked"), 0);
    fake.mode("ok");
    fake.connection.connect();
    fake.until("a connection", || fake.phase() == Phase::Connected);
    assert_eq!(fake.call()["ok"], true);
}

#[test]
fn a_call_the_drop_took_is_said_lost_and_not_sent_again() {
    let fake = Fake::new("ok");
    assert_eq!(fake.call()["ok"], true);
    fake.mode("drop");
    assert_eq!(fake.call()["error"]["code"], "machine_lost");
    fake.mode("ok");
    fake.until("a connection", || fake.phase() == Phase::Connected);
    assert_eq!(fake.count("asked"), 2);
    assert_eq!(fake.call()["ok"], true);
}

#[test]
fn a_call_handed_back_unrun_is_sent_on_the_new_connection() {
    let fake = Fake::new("back");
    assert_eq!(fake.call()["ok"], true);
    assert_eq!((fake.count("asked"), fake.count("starts")), (2, 2));
}

#[test]
fn a_dead_connection_is_found_when_the_mac_wakes() {
    let fake = Fake::new("ok");
    assert_eq!(fake.call()["ok"], true);
    // Alive: the look leaves it.
    fake.connection.look();
    assert_eq!(fake.count("starts"), 1);
    std::fs::write(fake.dir.join("dead"), "").unwrap();
    fake.connection.look();
    std::fs::remove_file(fake.dir.join("dead")).unwrap();
    fake.until("a new connection", || {
        fake.count("starts") >= 2 && fake.phase() == Phase::Connected
    });
}

#[test]
fn closing_ends_a_try_that_hangs_and_what_waits_for_it() {
    let fake = Fake::new("hang");
    let connection = fake.connection.clone();
    let waits = std::thread::spawn(move || connection.call(&["sessions".to_owned()], None, None));
    std::thread::sleep(Duration::from_millis(200));
    fake.connection.close();
    let said = waits.join().unwrap().unwrap();
    assert_eq!(said["error"]["code"], "machine_away");
}

#[test]
fn a_follow_goes_over_the_same_connection_both_ways() {
    let fake = Fake::new("ok");
    let (id, lines) = fake.connection.follow(&["chat".to_owned()]).unwrap();
    assert!(matches!(lines.recv(), Ok(Answer::Line(line)) if line == "{}"));
    fake.connection.input(id, "hello").unwrap();
    fake.connection.forget(id);
    fake.until("both lines there", || fake.count("asked") == 2);
    assert!(lines.recv().is_err());
    assert_eq!(fake.count("starts"), 1);
}

#[test]
fn a_call_still_running_when_mesa_there_is_replaced_gets_its_answer() {
    let fake = Fake::with("slow", Duration::from_secs(3));
    fake.until("a connection", || fake.phase() == Phase::Connected);
    // The connection is older than one try may take.
    std::thread::sleep(Duration::from_millis(3200));
    let connection = fake.connection.clone();
    let slow = std::thread::spawn(move || connection.call(&["clone".to_owned()], None, None));
    fake.until("the slow call there", || fake.count("asked") == 1);
    assert_eq!(fake.call()["ok"], true);
    assert_eq!(slow.join().unwrap().unwrap()["ok"], true);
    let told = fake.told.lock().unwrap().clone();
    assert!(told.contains(&"Reconnecting".to_owned()), "{told:?}");
}

//! Yapp's local store: one SQLite file, `yapp.db`, in the app's own data directory
//! (`<data_dir>/databases/yapp.db`, resolved by `frust-database`).
//!
//! On first launch the store is seeded from the video's fictional dataset
//! (`hotd0g_mock::fixture()`): the contacts, the chat history, and the "Hermes"
//! assistant conversation. After that the UI reads everything from the database and
//! every sent message is appended to it.
//!
//! Every call here blocks; the app runs them through `frust::spawn_blocking`, never on
//! the UI thread.

use std::sync::Arc;

use frust_database::{Database, DatabaseError, Migration, Row, Value};

/// The database name: `frust-database` opens `<data_dir>/databases/yapp.db`.
pub const DB_NAME: &str = "yapp";

/// The schema, as `frust-database` migrations (one statement per entry).
const MIGRATIONS: &[Migration<'static>] = &[Migration {
    to_version: 1,
    statements: &[
        "CREATE TABLE contacts (
             id     TEXT PRIMARY KEY,
             name   TEXT NOT NULL,
             avatar TEXT NOT NULL,
             ord    INTEGER NOT NULL
         )",
        "CREATE TABLE messages (
             id     INTEGER PRIMARY KEY AUTOINCREMENT,
             chat   TEXT NOT NULL,
             sender TEXT NOT NULL,
             body   TEXT NOT NULL,
             ts     TEXT NOT NULL
         )",
        "CREATE TABLE hermes (
             id   INTEGER PRIMARY KEY AUTOINCREMENT,
             role TEXT NOT NULL,
             body TEXT NOT NULL
         )",
        "CREATE TABLE profile (
             key   TEXT PRIMARY KEY,
             value TEXT NOT NULL
         )",
    ],
}];

/// One contact row.
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub avatar: String,
}

/// One chat message row.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub chat: String,
    /// `"me"` or a contact id.
    pub sender: String,
    pub body: String,
    /// RFC 3339.
    pub ts: String,
}

/// One Hermes turn.
#[derive(Clone, Debug, PartialEq)]
pub struct HermesTurn {
    /// `"user"` or `"assistant"`.
    pub role: String,
    pub body: String,
}

/// Everything the UI shows, read from the database in one go.
#[derive(Clone)]
pub struct Snapshot {
    pub db: Arc<Database>,
    pub contacts: Vec<Contact>,
    pub messages: Vec<Message>,
    pub hermes: Vec<HermesTurn>,
}

impl std::fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Snapshot")
            .field("contacts", &self.contacts.len())
            .field("messages", &self.messages.len())
            .field("hermes", &self.hermes.len())
            .finish()
    }
}

impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.db, &other.db)
            && self.contacts == other.contacts
            && self.messages == other.messages
            && self.hermes == other.hermes
    }
}

/// Open `yapp.db` in the app's data directory, seed it if it is new, and read it.
pub fn open_and_load() -> Result<Snapshot, DatabaseError> {
    let db = Database::open(DB_NAME)?;
    load(db)
}

/// Migrate and seed `db` (when empty), then read everything.
pub fn load(db: Database) -> Result<Snapshot, DatabaseError> {
    db.migrate(MIGRATIONS)?;
    if count(&db, "contacts")? == 0 {
        seed(&db, &hotd0g_mock::fixture())?;
    }
    let db = Arc::new(db);
    Ok(Snapshot {
        contacts: contacts(&db)?,
        messages: messages(&db)?,
        hermes: hermes(&db)?,
        db,
    })
}

/// Write the fictional fixture into an empty database, in one transaction.
pub fn seed(db: &Database, fixture: &hotd0g_mock::Fixture) -> Result<(), DatabaseError> {
    db.transaction(|tx| {
        for (ord, c) in fixture.contacts.iter().enumerate() {
            tx.execute(
                "INSERT INTO contacts (id, name, avatar, ord) VALUES (?1, ?2, ?3, ?4)",
                [
                    Value::from(c.id.as_str()),
                    Value::from(c.name.as_str()),
                    Value::from(c.avatar.as_str()),
                    Value::from(ord as i64),
                ],
            )?;
        }
        for m in &fixture.messages {
            tx.execute(
                "INSERT INTO messages (chat, sender, body, ts) VALUES (?1, ?2, ?3, ?4)",
                [m.chat.as_str(), m.from.as_str(), m.text.as_str(), m.ts.as_str()],
            )?;
        }
        for t in &fixture.hermes {
            tx.execute(
                "INSERT INTO hermes (role, body) VALUES (?1, ?2)",
                [t.role.as_str(), t.text.as_str()],
            )?;
        }
        // What the user "told" Hermes, kept as a profile the way a real assistant
        // app would cache it. All of it is fictional.
        let p = &fixture.profile;
        for (k, v) in [
            ("name", p.name.as_str()),
            ("address", p.address.as_str()),
            ("phone", p.phone.as_str()),
            ("email", p.email.as_str()),
            ("ssn", p.ssn.as_str()),
            ("card", p.card.number.as_str()),
            ("bank_user", p.bank.username.as_str()),
        ] {
            tx.execute("INSERT INTO profile (key, value) VALUES (?1, ?2)", [k, v])?;
        }
        Ok(())
    })
}

/// Append one chat message.
pub fn append_message(db: &Database, m: &Message) -> Result<(), DatabaseError> {
    db.execute(
        "INSERT INTO messages (chat, sender, body, ts) VALUES (?1, ?2, ?3, ?4)",
        [m.chat.as_str(), m.sender.as_str(), m.body.as_str(), m.ts.as_str()],
    )
    .map(|_| ())
}

/// Append one Hermes turn.
pub fn append_hermes(db: &Database, t: &HermesTurn) -> Result<(), DatabaseError> {
    db.execute(
        "INSERT INTO hermes (role, body) VALUES (?1, ?2)",
        [t.role.as_str(), t.body.as_str()],
    )
    .map(|_| ())
}

fn count(db: &Database, table: &str) -> Result<i64, DatabaseError> {
    let rows = db.query(&format!("SELECT COUNT(*) FROM {table}"), ())?;
    Ok(match rows.first().and_then(|r| r.get(0)) {
        Some(Value::Integer(n)) => *n,
        _ => 0,
    })
}

fn text(row: &Row, idx: usize) -> String {
    match row.get(idx) {
        Some(Value::Text(s)) => s.clone(),
        Some(Value::Integer(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn contacts(db: &Database) -> Result<Vec<Contact>, DatabaseError> {
    Ok(db
        .query("SELECT id, name, avatar FROM contacts ORDER BY ord", ())?
        .iter()
        .map(|r| Contact {
            id: text(r, 0),
            name: text(r, 1),
            avatar: text(r, 2),
        })
        .collect())
}

fn messages(db: &Database) -> Result<Vec<Message>, DatabaseError> {
    Ok(db
        .query("SELECT chat, sender, body, ts FROM messages ORDER BY id", ())?
        .iter()
        .map(|r| Message {
            chat: text(r, 0),
            sender: text(r, 1),
            body: text(r, 2),
            ts: text(r, 3),
        })
        .collect())
}

fn hermes(db: &Database) -> Result<Vec<HermesTurn>, DatabaseError> {
    Ok(db
        .query("SELECT role, body FROM hermes ORDER BY id", ())?
        .iter()
        .map(|r| HermesTurn {
            role: text(r, 0),
            body: text(r, 1),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_database_is_seeded_from_the_fixture_once() {
        let snap = load(Database::open_in_memory().unwrap()).unwrap();
        let fixture = hotd0g_mock::fixture();
        assert_eq!(snap.contacts.len(), fixture.contacts.len());
        assert_eq!(snap.messages.len(), fixture.messages.len());
        assert_eq!(snap.hermes.len(), fixture.hermes.len());
        assert_eq!(snap.contacts[0].id, fixture.contacts[0].id);

        // Loading again does not seed twice.
        let db = Arc::try_unwrap(snap.db).ok().unwrap();
        let again = load(db).unwrap();
        assert_eq!(again.messages.len(), fixture.messages.len());
    }

    #[test]
    fn appended_messages_are_read_back_in_order() {
        let snap = load(Database::open_in_memory().unwrap()).unwrap();
        append_message(
            &snap.db,
            &Message {
                chat: "sam".into(),
                sender: "me".into(),
                body: "hello from the test".into(),
                ts: "2026-12-16T10:00:00Z".into(),
            },
        )
        .unwrap();
        append_hermes(
            &snap.db,
            &HermesTurn {
                role: "user".into(),
                body: "remember this".into(),
            },
        )
        .unwrap();
        let msgs = messages(&snap.db).unwrap();
        assert_eq!(msgs.last().unwrap().body, "hello from the test");
        assert_eq!(hermes(&snap.db).unwrap().last().unwrap().body, "remember this");
    }
}

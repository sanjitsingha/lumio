//! Keeps secrets in the desktop's keyring (the freedesktop Secret Service:
//! GNOME Keyring on elementary OS), never in a file of Lummo's own.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gtk::gio;
use gtk::glib::variant::ObjectPath;
use gtk::glib::{self, ToVariant, Variant};

use super::gala;

const BUS: &str = "org.freedesktop.secrets";
const ROOT: &str = "/org/freedesktop/secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const TIMEOUT_MS: i32 = 10_000;
/// How long the keyring's own password question may stay open.
const UNLOCK_WITHIN: Duration = Duration::from_secs(60);

fn call(bus: &gio::DBusConnection, path: &str, iface: &str, method: &str, args: Option<&Variant>) -> Result<Variant, String> {
    bus.call_sync(Some(BUS), path, iface, method, args, None, gio::DBusCallFlags::NONE, TIMEOUT_MS, gio::Cancellable::NONE)
        .map_err(|e| format!("the system keyring did not answer: {e}"))
}

fn object_path(path: &str) -> Result<ObjectPath, String> {
    ObjectPath::try_from(path.to_string()).map_err(|e| e.to_string())
}

fn attributes(name: &str) -> HashMap<String, String> {
    HashMap::from([("application".into(), "com.lumio.desktop".into()), ("name".into(), name.to_string())])
}

/// Lets go of the session with the keyring when the work is done.
struct Session<'a> {
    bus: &'a gio::DBusConnection,
    path: String,
}

impl<'a> Session<'a> {
    fn open(bus: &'a gio::DBusConnection) -> Result<Self, String> {
        let reply = call(bus, ROOT, SERVICE, "OpenSession", Some(&("plain", "".to_variant()).to_variant()))?;
        let path = reply.child_value(1).str().ok_or("the system keyring gave no session")?.to_string();
        Ok(Self { bus, path })
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        let _ = call(self.bus, &self.path, "org.freedesktop.Secret.Session", "Close", None);
    }
}

/// Unlocks a collection or an item; the keyring asks for its password itself when it has to.
fn unlock(bus: &gio::DBusConnection, path: &str, iface: &str) -> Result<(), String> {
    let locked = || -> Result<bool, String> {
        let reply = call(bus, path, "org.freedesktop.DBus.Properties", "Get", Some(&(iface, "Locked").to_variant()))?;
        Ok(reply.child_value(0).as_variant().and_then(|v| v.get::<bool>()).unwrap_or(false))
    };
    if !locked()? {
        return Ok(());
    }
    let reply = call(bus, ROOT, SERVICE, "Unlock", Some(&(vec![object_path(path)?],).to_variant()))?;
    let prompt = reply.child_value(1).str().unwrap_or("/").to_string();
    if prompt != "/" {
        call(bus, &prompt, "org.freedesktop.Secret.Prompt", "Prompt", Some(&("",).to_variant()))?;
    }
    let asked = Instant::now();
    while locked()? {
        if asked.elapsed() > UNLOCK_WITHIN {
            return Err("the system keyring is locked".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

fn find(bus: &gio::DBusConnection, name: &str) -> Result<Vec<String>, String> {
    let reply = call(bus, ROOT, SERVICE, "SearchItems", Some(&(attributes(name),).to_variant()))?;
    let paths = |i: usize| -> Vec<String> { reply.child_value(i).iter().filter_map(|p| p.str().map(str::to_string)).collect() };
    Ok([paths(0), paths(1)].concat())
}

pub fn set(name: &str, label: &str, secret: &str) -> Result<(), String> {
    let bus = gala::session_bus()?;
    let reply = call(&bus, ROOT, SERVICE, "ReadAlias", Some(&("default",).to_variant()))?;
    let collection = reply.child_value(0).str().unwrap_or("/").to_string();
    if collection == "/" {
        return Err("this system has no keyring to keep the key in".into());
    }
    unlock(&bus, &collection, COLLECTION)?;
    let session = Session::open(&bus)?;
    let properties = glib::VariantDict::new(None);
    properties.insert_value("org.freedesktop.Secret.Item.Label", &label.to_variant());
    properties.insert_value("org.freedesktop.Secret.Item.Attributes", &attributes(name).to_variant());
    let secret = (object_path(&session.path)?, Vec::<u8>::new(), secret.as_bytes().to_vec(), "text/plain").to_variant();
    let args = Variant::tuple_from_iter([properties.end(), secret, true.to_variant()]);
    let reply = call(&bus, &collection, COLLECTION, "CreateItem", Some(&args))?;
    match reply.child_value(0).str() {
        Some(item) if item != "/" => Ok(()),
        _ => Err("the system keyring did not save the key".into()),
    }
}

pub fn get(name: &str) -> Result<Option<String>, String> {
    let bus = gala::session_bus()?;
    let Some(item) = find(&bus, name)?.into_iter().next() else { return Ok(None) };
    unlock(&bus, &item, ITEM)?;
    let session = Session::open(&bus)?;
    let reply = call(&bus, &item, ITEM, "GetSecret", Some(&(object_path(&session.path)?,).to_variant()))?;
    let bytes = reply.child_value(0).child_value(2).get::<Vec<u8>>().ok_or("the system keyring gave no key")?;
    String::from_utf8(bytes).map(Some).map_err(|e| e.to_string())
}

pub fn delete(name: &str) -> Result<(), String> {
    let bus = gala::session_bus()?;
    for item in find(&bus, name)? {
        call(&bus, &item, ITEM, "Delete", None)?;
    }
    Ok(())
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The commands that a save uses.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw, random_id};
use penpot_sync_engine::value::Value;

use super::World;
use super::world::Version;

pub type Answer = Result<Value, (u16, String)>;

fn key(name: &str) -> Keyword {
    Keyword::new(name)
}

fn id(params: &Value, name: &str) -> Result<Uuid, (u16, String)> {
    params.get(key(name)).as_uuid().ok_or((400, format!("no {name}")))
}

fn not_there() -> (u16, String) {
    (404, "not found".into())
}

pub fn answer(world: &mut World, command: &str, params: &Value) -> Answer {
    match command {
        "get-file" => Ok(world.files.get(&id(params, "id")?).ok_or_else(not_there)?.value()),
        "get-page" => {
            let file = world.files.get(&id(params, "file-id")?).ok_or_else(not_there)?;
            Ok(file.state.page(id(params, "page-id")?).ok_or_else(not_there)?.to_value())
        }
        "get-project-files" => rows(world, id(params, "project-id")?),
        "update-file" => update(world, params),
        "create-file-snapshot" => {
            let file = world.files.get_mut(&id(params, "file-id")?).ok_or_else(not_there)?;
            file.keep_version(params.get(key("label")).as_text().unwrap_or_default(), false);
            let said = say(&file.versions[0]);
            Ok(said)
        }
        "get-file-snapshots" => {
            let file = world.files.get(&id(params, "file-id")?).ok_or_else(not_there)?;
            Ok(Value::vector(file.versions.iter().map(say).collect()))
        }
        "restore-file-snapshot" => {
            let (version, file) = (id(params, "id")?, id(params, "file-id")?);
            let file = world.files.get_mut(&file).ok_or_else(not_there)?;
            // The copy of the file as it is now is made first, and it is not looked at.
            file.keep_version("", true);
            let version = file.versions.iter().find(|known| known.id == version).ok_or_else(not_there)?;
            let vern = file.state.file.get(key("vern")).clone();
            file.state = version.state.clone();
            file.state.file.set(key("vern"), vern);
            file.revn += 1;
            // As Penpot: a save that was made before it is refused.
            file.give_new_vern();
            Ok(Value::Nil)
        }
        "delete-file-snapshot" => {
            let (version, file) = (id(params, "id")?, id(params, "file-id")?);
            let file = world.files.get_mut(&file).ok_or_else(not_there)?;
            file.versions.retain(|known| known.id != version);
            Ok(Value::Nil)
        }
        "update-file-library-sync-status" => {
            world.taken.push((id(params, "file-id")?, id(params, "library-id")?));
            Ok(Value::Nil)
        }
        // `penpot-cli` asks for the fonts of a file that it reads.
        "get-font-variants" => Ok(Value::vector(Vec::new())),
        other => Err((404, format!("no command {other}"))),
    }
}

fn say(version: &Version) -> Value {
    Value::map([
        (kw::ID, version.id.into()),
        (key("label"), version.label.as_str().into()),
        (key("revn"), (version.revn as f64).into()),
        (key("created-by"), if version.is_copy { "system" } else { "user" }.into()),
    ])
}

fn rows(world: &World, project: Uuid) -> Answer {
    let of_it = world.files.values().map(super::world::Kept::value);
    let of_it = of_it.filter(|file| file.get(key("project-id")).as_uuid() == Some(project));
    let row = |file: Value| {
        let keys = ["id", "name", "revn", "vern", "is-shared", "modified-at"].map(key);
        Value::map(keys.map(|key| (key, file.get(key))))
    };
    Ok(Value::vector(of_it.map(row).collect()))
}

pub fn update(world: &mut World, params: &Value) -> Answer {
    let (file, session) = (id(params, "id")?, id(params, "session-id")?);
    let kept = world.files.get_mut(&file).ok_or_else(not_there)?;
    let revn = params.get(key("revn")).as_number().ok_or((400, "no revn".into()))? as u64;
    if params.get(key("vern")) != kept.state.file.get(key("vern")).clone() {
        return Err((400, "vern-conflict".into()));
    }
    if revn > kept.revn {
        return Err((400, "revn-conflict".into()));
    }
    let changes = params.get(key("changes"));
    let changes = changes.items().ok_or((400, "no changes".into()))?;
    kept.save(changes).map_err(|why| (400, format!("params-validation {why}")))?;
    let of_others = world.saves.iter().filter(|(of, by, _)| *of == file && *by != Some(session));
    let lagged = of_others.map(|(_, by, _)| Value::map([(key("session-id"), by.unwrap_or_else(random_id).into())]));
    let lagged = if revn + 1 < kept.revn { lagged.collect() } else { Vec::new() };
    world.saves.push((file, Some(session), changes.len()));
    Ok(Value::map([
        (key("revn"), (kept.revn as f64).into()),
        (key("lagged"), Value::vector(lagged)),
    ]))
}

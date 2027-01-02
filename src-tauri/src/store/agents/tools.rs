use super::*;
use Action::*;

#[derive(Clone, Copy, PartialEq)]
enum Area {
    Files,
    Records,
    Calendar,
    Profile,
    Summary,
    General,
}
use Area::*;

struct Tool {
    name: &'static str,
    area: Area,
    act: Action,
    description: &'static str,
    fields: &'static str,
}

const TOOLS:&[Tool]=&[
    tool("proposal_status",General,Read,"Check the status of your own pending change or draft by proposal ID. No history or object data.","id"),
    tool("describe_access",General,Read,"Current permitted sections, creation targets, formats and modes. No data or secrets.",""),
    tool("describe_format",General,Read,"Get an example and field specification for a document suffix or record kind.","kind"),
    tool("list_workspace",Files,Read,"Page through accessible folders and documents. Filter by folder subtree or name.","?folder ?query ?offset ?limit"),
    tool("search",General,Read,"Search readable documents, events and personal records by name or text.","query ?offset ?limit"),
    tool("create_folder",Files,Add,"Create a folder under folder (omit for profile root).","name ?folder"),
    tool("update_folder",Files,Edit,"Set folder preferences or pin using value {pinned:boolean} or {view,sort}.","folder value version"),
    tool("move_folder",Files,Edit,"Rename and/or move a folder. destination is its new parent (empty for root).","folder destination to version"),
    tool("delete_folder",Files,Delete,"Remove a folder and its entire permitted contents.","folder version"),
    tool("read_document",Files,Read,"Read UTF-8 text or structured JSON. folder is relative, name includes the full suffix.","folder name"),
    tool("create_document",Files,Add,"Create a new document without overwrite. value is text or JSON, omitted for default contents.","folder name ?value"),
    tool("update_document",Files,Edit,"Replace an existing document with validated text or JSON.","folder name value version"),
    tool("patch_document",Files,Edit,"Apply RFC 6902 add, remove, replace or move operations to structured document elements, e.g. /rows/0/cells/a.","folder name patch version"),
    tool("edit_task",Files,Edit,"Create or update a board or Gantt task by number. Pass value with changed fields, optional number and column id (empty for backlog).","folder name value ?number ?column version"),
    tool("move_document",Files,Edit,"Move or rename an existing document, preserving type and UID.","folder name destination to version"),
    tool("delete_document",Files,Delete,"Delete a whole document.","folder name version"),
    tool("list_calendar_events",Calendar,Read,"Events intersecting [start,end), local YYYY-MM-DDTHH:mm. Birthdays are computed from contacts.","start end ?offset ?limit"),
    tool("create_calendar_event",Calendar,Add,"Create event using {title,description,start,end,allDay,color}. Local YYYY-MM-DDTHH:mm, end exclusive, color #RRGGBB.","value"),
    tool("update_calendar_event",Calendar,Edit,"Replace one event, same fields as create_calendar_event.","id value version"),
    tool("delete_calendar_event",Calendar,Delete,"Remove one calendar event.","id version"),
    tool("list_records",Records,Read,"Page through a permitted kind. Optionally select id or filter by text.","kind ?id ?query ?offset ?limit"),
    tool("create_record",Records,Add,"Insert a new record. ID generated except diary YYYY-MM-DD. Parent IDs must belong to this profile.","kind value"),
    tool("update_record",Records,Edit,"Merge value into a record by ID. Singleton settings can be initialized with their fixed ID.","kind id value version"),
    tool("delete_record",Records,Delete,"Delete a record and its dependent records.","kind id version"),
    tool("read_profile",Profile,Read,"Read this profile's login, PNG avatar, favoriteTools and toolOrder.",""),
    tool("update_profile",Profile,Edit,"Set value {avatar:base64 PNG 256x256} or {toolOrder,favoriteTools}.","value version"),
    tool("delete_avatar",Profile,Delete,"Remove the profile photo.","version"),
    tool("today_summary",Summary,Read,"Summary for date YYYY-MM-DD, startMs and endMs as Unix milliseconds. Only permitted source sections are included.","date startMs endMs")
];

const fn tool(
    name: &'static str,
    area: Area,
    act: Action,
    description: &'static str,
    fields: &'static str,
) -> Tool {
    Tool {
        name,
        area,
        act,
        description,
        fields,
    }
}

impl Access {
    fn visible(&self, t: &Tool) -> bool {
        match t.area {
            General if t.name == "search" => self
                .roots
                .values()
                .chain(self.policy.sections.values())
                .any(|g| g.allows(Read)),
            General => true,
            Files => self.roots.values().any(|g| {
                g.allows(t.act)
                    && match t.name {
                        "edit_task" => g
                            .formats
                            .iter()
                            .any(|ext| matches!(ext.as_str(), files::BOARD | ".gantt.json")),
                        "patch_document" => g.formats.iter().any(|ext| ext.ends_with(".json")),
                        _ => true,
                    }
            }),
            Records => !self.kinds(t.act).is_empty(),
            Calendar => self.section("calendar").allows(t.act),
            Summary => self.section("today").allows(Read),
            Profile => self.section("profile").allows(t.act),
        }
    }

    fn definition(&self, t: &Tool) -> Value {
        let mut properties = json!({});
        let mut required = vec![];
        for field in t.fields.split_whitespace() {
            let key = field.trim_start_matches('?');
            if field == key {
                required.push(key);
            }
            properties[key] = match key {
                "kind" if t.area == Records => json!({"type":"string","enum":self.kinds(t.act)}),
                "value" if matches!(t.name, "create_document" | "update_document") => {
                    json!({"type":["object","string"]})
                }
                "value" => json!({"type":"object"}),
                "patch" => json!({"type":"array","items":{"type":"object"}}),
                "startMs" | "endMs" | "number" | "offset" | "limit" => {
                    json!({"type":"integer","minimum":0})
                }
                "version" => {
                    json!({"type":"string","description":"Use version from the latest read or list. On conflict read again before editing."})
                }
                _ => json!({"type":"string"}),
            }
        }
        if t.act != Read {
            properties["draft"] = json!({"type":"boolean","description":"Save in your private proposal workspace. Requires user publication."});
            properties["taskTitle"] = json!({"type":"string","description":"Optional short task label, never include secrets."});
        }
        json!({"name":t.name,"description":t.description,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}})
    }
}

pub(super) fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .ok_or_else(|| anyhow::anyhow!("invalidArguments"))
}

pub(super) fn page(v: &Value, rows: Vec<Value>) -> Value {
    let start = v["offset"].as_u64().unwrap_or(0) as usize;
    let size = v["limit"].as_u64().unwrap_or(50).clamp(1, 100) as usize;
    let next = start.saturating_add(size);
    json!({"items":rows.iter().skip(start).take(size).collect::<Vec<_>>(),"nextOffset":(next<rows.len()).then_some(next)})
}

impl Session {
    pub fn tools(&mut self) -> Result<Vec<Value>> {
        let _lock = self.store.lock()?;
        let access = self.access()?;
        Ok(TOOLS
            .iter()
            .filter(|t| access.visible(t))
            .map(|t| access.definition(t))
            .collect())
    }

    pub(super) fn execute(&mut self, req: Request) -> Result<Value> {
        let p = self.store.active.clone();
        self.store.execute(p.as_deref(), req, None)
    }

    pub fn call(&mut self, name: &str, v: Value) -> Result<Value> {
        let _lock = self.store.lock()?;
        let a = self.access()?;
        let t = TOOLS
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| anyhow::anyhow!("unknownOperation"))?;
        let result = self.dispatch(&a, t, &v);
        if t.act == Read || result.is_err() {
            let status = match &result {
                Ok(_) => "read",
                Err(e) if e.to_string() == "accessDenied" => "denied",
                Err(_) => "error",
            };
            self.log_attempt(&a, name, &v, status)?;
        }
        let profile = self.store.active_profile()?;
        let target = if result.is_err() {
            String::new()
        } else {
            ["kind", "folder", "name", "id"]
                .iter()
                .filter_map(|k| v[*k].as_str())
                .collect::<Vec<_>>()
                .join("/")
                .chars()
                .take(240)
                .collect()
        };
        let db = &self.store.db;
        db.execute(
            "UPDATE mcp_connections SET last_used=unixepoch(),seen=unixepoch() WHERE id=?",
            [&self.id],
        )?;
        db.execute(
            "INSERT INTO mcp_log(profile,agent,operation,target,success) VALUES(?,?,?,?,?)",
            params![profile, a.name, name, target, result.is_ok()],
        )?;
        db.execute("DELETE FROM mcp_log WHERE profile=?1 AND rowid<=(SELECT rowid FROM mcp_log WHERE profile=?1 ORDER BY rowid DESC LIMIT 1 OFFSET 1000)",[profile])?;
        result
    }

    fn dispatch(&mut self, a: &Access, t: &Tool, v: &Value) -> Result<Value> {
        ensure!(a.visible(t), "accessDenied");
        let fields = v
            .as_object()
            .ok_or_else(|| anyhow::anyhow!("invalidArguments"))?;
        for key in fields.keys() {
            if t.act != Read
                && ((key == "draft" && v[key].is_boolean())
                    || (key == "taskTitle" && v[key].as_str().is_some_and(|s| s.len() <= 240)))
            {
                continue;
            }
            ensure!(
                t.fields
                    .split_whitespace()
                    .any(|f| f.trim_start_matches('?') == key),
                "invalidArguments"
            );
        }
        for f in t.fields.split_whitespace() {
            let k = f.trim_start_matches('?');
            if f != k && !fields.contains_key(k) {
                continue;
            }
            let valid = match k {
                "value" => {
                    v[k].is_object()
                        || (matches!(t.name, "create_document" | "update_document")
                            && v[k].is_string())
                }
                "patch" => v[k].is_array(),
                "number" | "startMs" | "endMs" | "offset" | "limit" => {
                    v[k].as_u64().is_some_and(|x| x <= 9_007_199_254_740_991)
                }
                _ => v[k].is_string(),
            };
            ensure!(valid, "invalidArguments");
        }
        if matches!(t.act, Edit | Delete) {
            ensure!(v["version"] == a.revision, "externalConflict");
        }

        if t.act != Read {
            return self.change(a, t.name, t.act, v, t.area == Files);
        }
        let mut result = match t.name {
            "proposal_status" => self.proposal_status(string(v, "id")?)?,
            "describe_access" => {
                json!({"approvalRequired":a.policy.approvals,"sections":a.policy.sections,"folders":a.roots.iter().filter(|(_,g)|g.mode!=Mode::None).collect::<BTreeMap<_,_>>(),"formats":"Folder paths use /. Empty root means all folders. Add permits only new objects. Use describe_format for details."})
            }
            "describe_format" => a.describe(string(v, "kind")?)?,
            "search" => {
                let q = string(v, "query")?.to_lowercase();
                ensure!(!q.trim().is_empty(), "invalidArguments");
                let mut hits = self.search_files(a, &q)?;
                hits.extend(self.search_data(a, &q)?);
                page(v, hits)
            }
            _ if t.area == Files => self.workspace(a, t.name, t.act, v, false)?,
            _ => self.data(a, t.name, t.act, v)?,
        };
        if t.act == Read
            && a.policy
                .sections
                .values()
                .chain(a.roots.values())
                .any(|g| g.allows(Edit))
        {
            result["version"] = json!(a.revision);
        }
        Ok(result)
    }
}

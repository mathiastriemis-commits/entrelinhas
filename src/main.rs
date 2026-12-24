#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, fs, path::PathBuf, sync::mpsc::{self, Receiver}, thread, time::Instant};

const BG: Color32 = Color32::from_rgb(252, 246, 184);
const INK: Color32 = Color32::from_rgb(0, 0, 0);
const GREEN: Color32 = Color32::from_rgb(30, 174, 105);
const RED: Color32 = Color32::from_rgb(132, 14, 14);
const CORAL: Color32 = Color32::from_rgb(224, 71, 37);
const ORANGE: Color32 = Color32::from_rgb(252, 168, 78);
const PALE: Color32 = Color32::from_rgb(252, 246, 184);
const MUTED: Color32 = Color32::from_rgb(52, 51, 58);
const PALETTE: [Color32; 7] = [
    Color32::from_rgb(132, 14, 14), Color32::from_rgb(224, 71, 37),
    Color32::from_rgb(252, 168, 78), Color32::from_rgb(30, 174, 105),
    Color32::from_rgb(44, 116, 141), Color32::from_rgb(57, 56, 150),
    Color32::from_rgb(87, 18, 72),
];
const COLOR_NAMES: [&str; 7] = ["vermelho-escuro", "coral", "laranja", "verde", "azul-petróleo", "índigo", "roxo"];
const NOTION_DATA_SOURCE: &str = "43b03221-8cfd-8195-890d-000bb4025e84";
const NOTION_DATABASE_URL: &str = "https://app.notion.com/p/43b032218cfd81269b97c55da43eaab1";
const NOTION_SERVICE: &str = "EntreLinhasNotion";
const NOTION_USER: &str = "notion-integration-token";

#[derive(Clone, Serialize, Deserialize)]
struct TimelineEvent { when: String, title: String, description: String }
#[derive(Clone, Serialize, Deserialize)]
struct Reality {
    id: u64, name: String, event: String, distance: u8, main: bool, x: f32, y: f32,
    #[serde(default)] timeline: Vec<TimelineEvent>,
    #[serde(default)] z: f32,
    #[serde(default)] manual: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Link { a: u64, b: u64 }
#[derive(Serialize, Deserialize)]
struct ProjectData { version: u32, realities: Vec<Reality>, links: Vec<Link>, selected: u64, next_id: u64 }
#[derive(Clone, Copy, PartialEq, Eq)]
enum DetailTab { Forma, Timeline, Conexoes }
#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode { TwoD, TwoHalfD, ThreeD, XY, XZ, ZY }
impl ViewMode {
    fn label(self) -> &'static str { match self { Self::TwoD=>"2D comum", Self::TwoHalfD=>"2.5D", Self::ThreeD=>"3D completo", Self::XY=>"Face X–Y", Self::XZ=>"Face X–Z", Self::ZY=>"Face Z–Y" } }
    fn is_face(self)->bool { matches!(self,Self::XY|Self::XZ|Self::ZY) }
}

#[derive(Clone)]
struct UpdateInfo { version: semver::Version, installer_url: String, release_url: String }
type UpdateCheckMessage = Result<Option<UpdateInfo>, String>;

struct App {
    realities: Vec<Reality>, links: Vec<Link>, selected: u64, next_id: u64,
    create_name: String, create_event: String, create_distance: u8, create_links: HashSet<u64>,
    timeline_when: String, timeline_title: String, timeline_description: String,
    detail_tab: DetailTab, drag_id: Option<u64>, confirm_create: bool, last_frame: Instant, animation_start: Instant, status: String,
    save_path: PathBuf, dirty: bool,
    notion_token_input: String, notion_setup_open: bool, notion_connected: bool,
    view_mode: ViewMode, zoom: f32, camera_center: [f32; 3], camera_yaw: f32, camera_pitch: f32, fullscreen: bool,
    editing_reality: bool, edit_name: String, edit_event: String, edit_distance: u8, confirm_delete: bool,
    update_receiver: Receiver<UpdateCheckMessage>, update_checking: bool, update_info: Option<UpdateInfo>,
    update_window_open: bool, update_message: String,
}

impl App {
    fn new() -> Self {
        let save_path = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("EntreLinhas").join("mapa.json");
        if let Ok(text) = fs::read_to_string(&save_path) {
            if let Ok(saved) = serde_json::from_str::<ProjectData>(&text) {
                if saved.version == 1 && !saved.realities.is_empty() {
                    let mut app = Self::from_data(saved, save_path);
                    app.status = "Mapa carregado deste computador.".into();
                    app.begin_update_check();
                    return app;
                }
            }
        }
        let mut app = Self {
            realities: vec![Reality { id: 0, name: "Linha Principal".into(), event: "Referência para comparar distâncias — não é a origem das outras realidades.".into(), distance: 0, main: true, x: 0.0, y: 0.0, z: 0.0, manual: true, timeline: vec![] }],
            links: vec![], selected: 0, next_id: 1,
            create_name: String::new(), create_event: String::new(), create_distance: 0, create_links: HashSet::new(),
            timeline_when: String::new(), timeline_title: String::new(), timeline_description: String::new(),
            detail_tab: DetailTab::Forma, drag_id: None, confirm_create: false, last_frame: Instant::now(), animation_start: Instant::now(),
            status: "Novo mapa · alterações salvas neste computador.".into(), save_path, dirty: true, notion_token_input: String::new(), notion_setup_open: false, notion_connected: Self::notion_token().is_ok(), view_mode: ViewMode::TwoD, zoom: 1.0, camera_center: [0.0;3], camera_yaw: -0.20, camera_pitch: -0.24, fullscreen: false,
            editing_reality:false, edit_name:String::new(), edit_event:String::new(), edit_distance:0, confirm_delete:false,
            update_receiver: mpsc::channel().1, update_checking:false, update_info:None, update_window_open:false, update_message:String::new(),
        };
        app.begin_update_check();
        app
    }
    fn from_data(data: ProjectData, save_path: PathBuf) -> Self {
        let valid: HashSet<u64> = data.realities.iter().map(|r| r.id).collect();
        let links = data.links.into_iter().filter(|e| valid.contains(&e.a) && valid.contains(&e.b) && e.a != e.b).collect();
        let selected = if valid.contains(&data.selected) { data.selected } else { data.realities[0].id };
        let center=data.realities.iter().find(|r|r.id==selected).map(|r|[r.x,r.y,r.z]).unwrap_or([0.0;3]);
        Self { realities: data.realities, links, selected, next_id: data.next_id,
            create_name: String::new(), create_event: String::new(), create_distance: 0, create_links: HashSet::new(),
            timeline_when: String::new(), timeline_title: String::new(), timeline_description: String::new(),
            detail_tab: DetailTab::Forma, drag_id: None, confirm_create: false, last_frame: Instant::now(), animation_start: Instant::now(), status: String::new(), save_path, dirty: false, notion_token_input: String::new(), notion_setup_open: false, notion_connected: Self::notion_token().is_ok(), view_mode: ViewMode::TwoD, zoom: 1.0, camera_center: center, camera_yaw: -0.20, camera_pitch: -0.24, fullscreen: false,
            editing_reality:false, edit_name:String::new(), edit_event:String::new(), edit_distance:0, confirm_delete:false,
            update_receiver:mpsc::channel().1, update_checking:false, update_info:None, update_window_open:false, update_message:String::new() }
    }
    fn begin_update_check(&mut self) {
        let (tx,rx)=mpsc::channel();self.update_receiver=rx;self.update_checking=true;self.update_message="Conferindo atualizações…".into();
        thread::spawn(move||{let result=Self::check_latest_release();let _=tx.send(result);});
    }
    fn check_latest_release() -> UpdateCheckMessage {
        const API:&str="https://api.github.com/repos/mathiastriemis-commits/entrelinhas/releases/latest";
        let client=reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(12)).user_agent("Entre-Linhas-Desktop").build().map_err(|e|e.to_string())?;
        let response=client.get(API).send().map_err(|e|e.to_string())?;
        if response.status()==reqwest::StatusCode::NOT_FOUND { return Err("Ainda não há uma versão publicada no GitHub Releases.".into()); }
        let status=response.status();let release:serde_json::Value=response.error_for_status().map_err(|e|format!("GitHub respondeu {status}: {e}"))?.json().map_err(|e|e.to_string())?;
        let tag=release.get("tag_name").and_then(|v|v.as_str()).ok_or("A resposta do GitHub veio sem tag de versão")?;
        let version=semver::Version::parse(tag.trim_start_matches('v')).map_err(|e|format!("Tag de versão inválida no GitHub ({tag}): {e}"))?;
        let current=semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("CARGO_PKG_VERSION deve ser semver");
        if version<=current{return Ok(None)}
        let assets=release.get("assets").and_then(|v|v.as_array()).ok_or("A release ainda não tem instalador anexado")?;
        let installer_url=assets.iter().find(|a|a.get("name").and_then(|v|v.as_str())==Some("Entre-Linhas-Setup.exe")).and_then(|a|a.get("browser_download_url")).and_then(|v|v.as_str()).ok_or("A release ainda não tem Entre-Linhas-Setup.exe")?.to_owned();
        let release_url=release.get("html_url").and_then(|v|v.as_str()).unwrap_or("https://github.com/mathiastriemis-commits/entrelinhas/releases").to_owned();
        Ok(Some(UpdateInfo{version,installer_url,release_url}))
    }
    fn poll_update_check(&mut self) {
        if !self.update_checking{return}
        match self.update_receiver.try_recv(){
            Ok(Ok(Some(info)))=>{self.update_message=format!("Atualização {} disponível",info.version);self.update_info=Some(info);self.update_window_open=true;self.update_checking=false;}
            Ok(Ok(None))=>{self.update_message="O Entre Linhas está atualizado.".into();self.update_checking=false;}
            Ok(Err(error))=>{self.update_message=format!("Não consegui conferir atualizações: {error}");self.update_checking=false;}
            Err(mpsc::TryRecvError::Empty)=>{}
            Err(mpsc::TryRecvError::Disconnected)=>{self.update_message="A verificação de atualizações foi interrompida.".into();self.update_checking=false;}
        }
    }
    fn configure_font(ctx: &egui::Context) {
        let mut candidates = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                candidates.push(parent.join("assets").join("Boris.ttf"));
                candidates.push(parent.join("assets").join("Boris.otf"));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("assets").join("Boris.ttf"));
            candidates.push(cwd.join("assets").join("Boris.otf"));
        }
        let Some(bytes) = candidates.into_iter().find_map(|path| fs::read(path).ok()) else { return; };
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("boris".to_owned(), egui::FontData::from_owned(bytes).into());
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "boris".to_owned());
        ctx.set_fonts(fonts);
        let mut style=(*ctx.style()).clone();
        style.text_styles.insert(egui::TextStyle::Body,FontId::proportional(17.0));
        style.text_styles.insert(egui::TextStyle::Button,FontId::proportional(16.0));
        style.text_styles.insert(egui::TextStyle::Small,FontId::proportional(14.0));
        style.text_styles.insert(egui::TextStyle::Heading,FontId::proportional(25.0));
        style.spacing.item_spacing=Vec2::new(6.0,4.0);
        style.spacing.button_padding=Vec2::new(8.0,5.0);
        ctx.set_style(style);
    }
    fn save(&mut self) {
        let data = ProjectData { version: 1, realities: self.realities.clone(), links: self.links.clone(), selected: self.selected, next_id: self.next_id };
        let result = (|| -> std::io::Result<()> {
            if let Some(parent) = self.save_path.parent() { fs::create_dir_all(parent)?; }
            let json = serde_json::to_vec_pretty(&data).map_err(std::io::Error::other)?;
            let temp = self.save_path.with_extension("json.tmp"); fs::write(&temp, json)?; fs::rename(temp, &self.save_path)?; Ok(())
        })();
        self.status = match result { Ok(()) => "Salvo neste computador".into(), Err(e) => format!("Falha ao salvar: {e}") };
        self.dirty = false;
    }
    fn connections(&self, id: u64) -> usize { self.links.iter().filter(|e| e.a == id || e.b == id).count() }
    fn has_link(&self, a: u64, b: u64) -> bool { self.links.iter().any(|e| (e.a == a && e.b == b) || (e.a == b && e.b == a)) }
    fn create_reality(&mut self) {
        let event = self.create_event.trim().to_owned();
        if event.is_empty() { self.confirm_create=false; self.status = "Preencha o Evento Nexus antes do Big Bang!".into(); return; }
        let id = self.next_id; self.next_id += 1;
        let angle = id as f32 * 2.399_963_1 - std::f32::consts::FRAC_PI_2;
        let radius = [90.0, 165.0, 240.0][self.create_distance.min(2) as usize];
        let name = if self.create_name.trim().is_empty() { format!("Realidade {id}") } else { self.create_name.trim().to_owned() };
        self.realities.push(Reality { id, name: name.clone(), event, distance: self.create_distance, main: false, x: angle.cos()*radius, y: angle.sin()*radius*0.78, z: 0.0, manual: false, timeline: vec![] });
        let selected_links: Vec<u64> = self.create_links.drain().collect();
        for other in selected_links { if !self.has_link(id, other) { self.links.push(Link { a: id, b: other }); } }
        self.selected = id; self.confirm_create=false; self.create_name.clear(); self.create_event.clear(); self.create_distance = 0; self.detail_tab = DetailTab::Forma;
        self.dirty = true; self.status = format!("{name} criada com Big Bang! Salvo neste computador.");
    }
    fn begin_edit_reality(&mut self) {
        if let Some(reality)=self.realities.iter().find(|r|r.id==self.selected) {
            self.edit_name=reality.name.clone();self.edit_event=reality.event.clone();self.edit_distance=reality.distance;
            self.editing_reality=true;self.confirm_delete=false;
        }
    }
    fn save_reality_edit(&mut self) {
        let name=self.edit_name.trim().to_owned();let event=self.edit_event.trim().to_owned();
        if name.is_empty() || event.is_empty() {self.status="Preencha o nome e o Evento Nexus antes de salvar.".into();return;}
        if let Some(reality)=self.realities.iter_mut().find(|r|r.id==self.selected) {
            reality.name=name;reality.event=event;
            if !reality.main {reality.distance=self.edit_distance.min(2);}
        }
        self.editing_reality=false;self.dirty=true;self.status="Realidade atualizada e salva neste computador.".into();
    }
    fn delete_selected_reality(&mut self) {
        let Some(idx)=self.realities.iter().position(|r|r.id==self.selected) else{return;};
        if self.realities[idx].main {self.confirm_delete=false;self.status="A Linha Principal é protegida e não pode ser excluída.".into();return;}
        let removed=self.realities.remove(idx);let removed_id=removed.id;
        self.links.retain(|link|link.a!=removed_id && link.b!=removed_id);
        self.selected=self.realities.iter().find(|r|r.main).or_else(||self.realities.first()).map(|r|r.id).unwrap_or(0);
        if let Some(current)=self.realities.iter().find(|r|r.id==self.selected){self.camera_center=[current.x,current.y,current.z];}
        self.editing_reality=false;self.confirm_delete=false;self.detail_tab=DetailTab::Forma;self.dirty=true;
        self.status=format!("{} foi excluída; seus laços também foram removidos.",removed.name);
    }
    fn add_timeline_event(&mut self) {
        if self.timeline_when.trim().is_empty() || self.timeline_title.trim().is_empty() || self.timeline_description.trim().is_empty() {
            self.status = "Preencha o marco temporal, o título e a descrição.".into(); return;
        }
        if let Some(reality) = self.realities.iter_mut().find(|r| r.id == self.selected) {
            reality.timeline.push(TimelineEvent { when: self.timeline_when.trim().into(), title: self.timeline_title.trim().into(), description: self.timeline_description.trim().into() });
        }
        self.timeline_when.clear(); self.timeline_title.clear(); self.timeline_description.clear(); self.dirty = true; self.status = "Acontecimento adicionado à linha do tempo.".into();
    }
    fn star_stats(&self, id: u64) -> (usize, usize, usize, Color32) {
        let count = self.connections(id); let cycle = count / 7; (count, 3 + count % 7, cycle + 1, PALETTE[count.min(6)])
    }
    fn draw_star(painter: &egui::Painter, center: Pos2, radius: f32, points: usize, layers: usize, color: Color32, angle: f32, selected: bool) {
        let layers = layers.max(1);
        for layer in 0..layers {
            let r = radius * (1.0 - 0.29 * layer as f32);
            let mut vertices = Vec::with_capacity(points * 2);
            for i in 0..points * 2 {
                let rr = if i % 2 == 0 { r } else { r * 0.46 };
                let a = angle - std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / points as f32;
                vertices.push(center + Vec2::new(a.cos() * rr, a.sin() * rr));
            }
            // Alternating background fills carve the centered star-shaped holes.
            let fill = if layer % 2 == 0 { color } else { BG };
            // Fill a concave star with center-to-edge triangles, then outline its points.
            for i in 0..vertices.len() {
                let next = (i + 1) % vertices.len();
                painter.add(Shape::convex_polygon(vec![center, vertices[i], vertices[next]], fill, Stroke::NONE));
                painter.line_segment([vertices[i], vertices[next]], Stroke::new(if selected { 2.4_f32 } else { 1.3_f32 }, INK));
            }
        }
    }
    fn step_physics(&mut self, dt: f32, rect: Rect) {
        if self.realities.len() < 2 || rect == Rect::NOTHING { return; }
        let scale = (rect.width().min(rect.height()) / 520.0).clamp(0.42, 1.0);
        for i in 0..self.realities.len() {
            if self.realities[i].main || self.realities[i].manual || self.drag_id == Some(self.realities[i].id) { continue; }
            let desired = [90.0,165.0,240.0][self.realities[i].distance.min(2) as usize] * scale;
            let p = Vec2::new(self.realities[i].x,self.realities[i].y);
            let len = p.length().max(1.0);
            let mut force = p / len * ((desired-len)*0.0015);
            for j in 0..self.realities.len() {
                if i==j { continue; }
                let delta=p-Vec2::new(self.realities[j].x,self.realities[j].y);
                let d=delta.length().max(1.0);
                force += delta/d * (420.0/(d*d+160.0));
            }
            for link in &self.links {
                let other=if link.a==self.realities[i].id {Some(link.b)} else if link.b==self.realities[i].id {Some(link.a)} else {None};
                if let Some(id)=other { if let Some(n)=self.realities.iter().find(|n|n.id==id) {
                    let delta=Vec2::new(n.x,n.y)-p;let d=delta.length().max(1.0);
                    force+=delta/d*((d-135.0*scale)*0.0007);
                }}
            }
            let factor=(dt*60.0).min(1.5);
            self.realities[i].x += force.x*factor;
            self.realities[i].y += force.y*factor;
        }
    }
    fn notion_entry() -> Result<keyring::Entry, String> {
        keyring::Entry::new(NOTION_SERVICE, NOTION_USER).map_err(|e| format!("Cofre do Windows: {e}"))
    }
    fn notion_token() -> Result<String, String> {
        let entry=Self::notion_entry()?;
        entry.get_password().map_err(|e|format!("Token não encontrado no Cofre do Windows ({}). Use Conectar Notion → Guardar token.",e))
    }
    fn save_notion_token(&mut self) {
        let token = self.notion_token_input.trim();
        if token.is_empty() { self.status = "Cole o token da integração do Notion no campo.".into(); return; }
        match Self::notion_entry().and_then(|entry| entry.set_password(token).map_err(|e| format!("Cofre do Windows: {e}"))) {
            Ok(()) => { self.notion_token_input.clear(); self.notion_connected = true; self.notion_setup_open = false; self.status = "Token guardado no Cofre de Credenciais do Windows.".into(); }
            Err(e) => self.status = format!("Não consegui guardar o token: {e}"),
        }
    }
    fn rich_text(value: &str) -> Vec<serde_json::Value> {
        let chars: Vec<char> = value.chars().collect();
        chars.chunks(1800).map(|chunk| serde_json::json!({"type":"text","text":{"content":chunk.iter().collect::<String>()}})).collect()
    }
    fn rich_text_value(property: &serde_json::Value) -> String {
        property.get("rich_text").and_then(|v| v.as_array()).map(|parts| parts.iter().filter_map(|p|p.pointer("/plain_text").and_then(|v|v.as_str())).collect::<String>()).unwrap_or_default()
    }
    fn notion_properties(reality: &Reality, links: &[u64]) -> serde_json::Value {
        let distance = ["Perto", "Médio", "Longe"][reality.distance.min(2) as usize];
        let timeline = serde_json::to_string(&reality.timeline).unwrap_or_else(|_| "[]".into());
        serde_json::json!({
            "Nome":{"title":Self::rich_text(&reality.name)},
            "App ID":{"number":reality.id as f64},
            "Evento Nexus":{"rich_text":Self::rich_text(&reality.event)},
            "Distância":{"select":{"name":distance}},
            "Linha Principal":{"checkbox":reality.main},
            "X":{"number":reality.x as f64},
            "Y":{"number":reality.y as f64},
            "Conexões (IDs)":{"rich_text":Self::rich_text(&serde_json::to_string(links).unwrap_or_else(|_| "[]".into()))},
            "Linha do Tempo (JSON)":{"rich_text":Self::rich_text(&timeline)}
        })
    }
    fn notion_request(client: &reqwest::blocking::Client, method: reqwest::Method, url: String, token: &str, body: Option<serde_json::Value>) -> Result<serde_json::Value, String> {
        let mut request=client.request(method,url).bearer_auth(token).header("Notion-Version","2025-09-03").header("Content-Type","application/json");
        if let Some(json)=body { request=request.json(&json); }
        let response=request.send().map_err(|e|format!("Falha de conexão com Notion: {e}"))?;
        let status=response.status(); let text=response.text().unwrap_or_default();
        let value:serde_json::Value=serde_json::from_str(&text).unwrap_or_else(|_|serde_json::json!({"message":text}));
        if !status.is_success(){return Err(format!("Notion respondeu {status}: {}",value.get("message").and_then(|v|v.as_str()).unwrap_or("erro sem descrição")));}
        Ok(value)
    }
    fn sync_notion(&mut self) {
        let token=match Self::notion_token(){Ok(token)=>token,Err(_)=>{self.notion_connected=false;self.notion_setup_open=true;self.status="Credencial ausente do Cofre do Windows. Guarde novamente o token da integração.".into();return;}};
        self.status="Sincronizando com Notion… · dados do app prevalecem em IDs iguais".into();
        let result=(||->Result<(),String>{
            let client=reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(25)).build().map_err(|e|e.to_string())?;
            let mut pages=Vec::<serde_json::Value>::new(); let mut cursor:Option<String>=None;
            loop {
                let mut body=serde_json::json!({"page_size":100});
                if let Some(ref c)=cursor {body["start_cursor"]=serde_json::Value::String(c.clone());}
                let response=Self::notion_request(&client,reqwest::Method::POST,format!("https://api.notion.com/v1/data_sources/{NOTION_DATA_SOURCE}/query"),&token,Some(body))?;
                pages.extend(response.get("results").and_then(|v|v.as_array()).cloned().unwrap_or_default());
                if !response.get("has_more").and_then(|v|v.as_bool()).unwrap_or(false){break;}
                cursor=response.get("next_cursor").and_then(|v|v.as_str()).map(str::to_owned);
                if cursor.is_none(){break;}
            }
            let mut remote_by_app=HashMap::<u64,(String,serde_json::Value)>::new();
            for page in pages {
                let props=&page["properties"];
                let app_id=props["App ID"]["number"].as_f64().map(|n|n as u64);
                if let (Some(id),Some(page_id))=(app_id,page["id"].as_str()) {remote_by_app.insert(id,(page_id.to_owned(),page));}
            }
            // Local realities win for IDs already present in both places. Notion-only IDs are imported below.
            let local_snapshot=self.realities.clone();
            for reality in &local_snapshot {
                let linked:Vec<u64>=self.links.iter().filter_map(|edge|if edge.a==reality.id{Some(edge.b)}else if edge.b==reality.id{Some(edge.a)}else{None}).collect();
                let properties=Self::notion_properties(reality,&linked);
                if let Some((page_id,_))=remote_by_app.remove(&reality.id){
                    Self::notion_request(&client,reqwest::Method::PATCH,format!("https://api.notion.com/v1/pages/{page_id}"),&token,Some(serde_json::json!({"properties":properties})))?;
                }else{
                    let created=Self::notion_request(&client,reqwest::Method::POST,"https://api.notion.com/v1/pages".into(),&token,Some(serde_json::json!({"parent":{"type":"data_source_id","data_source_id":NOTION_DATA_SOURCE},"properties":properties})))?;
                    if let Some(page_id)=created.get("id").and_then(|v|v.as_str()).map(str::to_owned){remote_by_app.insert(reality.id,(page_id,created));}
                }
            }
            let mut imported=Vec::<Reality>::new();let mut imported_links=Vec::<(u64,Vec<u64>)>::new();
            for (id,(_,page)) in remote_by_app {
                let props=&page["properties"];
                let name=props["Nome"]["title"].as_array().and_then(|a|a.first()).and_then(|v|v["plain_text"].as_str()).unwrap_or("Realidade importada").to_owned();
                let event=Self::rich_text_value(&props["Evento Nexus"]);
                let distance=match props["Distância"]["select"]["name"].as_str().unwrap_or("Perto"){"Médio"=>1,"Longe"=>2,_=>0};
                let main=props["Linha Principal"]["checkbox"].as_bool().unwrap_or(false);
                let x=props["X"]["number"].as_f64().unwrap_or(0.0) as f32;let y=props["Y"]["number"].as_f64().unwrap_or(0.0) as f32;
                let timeline_text=Self::rich_text_value(&props["Linha do Tempo (JSON)"]);
                let timeline=serde_json::from_str::<Vec<TimelineEvent>>(&timeline_text).unwrap_or_default();
                let linked=serde_json::from_str::<Vec<u64>>(&Self::rich_text_value(&props["Conexões (IDs)"])).unwrap_or_default();
                if !self.realities.iter().any(|r|r.id==id) {imported.push(Reality{id,name,event,distance,main,x,y,z:0.0,manual:false,timeline});imported_links.push((id,linked));}
            }
            let imported_ids:HashSet<u64>=imported.iter().map(|r|r.id).collect();
            self.realities.extend(imported);
            for (id,neighbors) in imported_links {for other in neighbors {if other!=id && (self.realities.iter().any(|r|r.id==other)) && !self.has_link(id,other){self.links.push(Link{a:id,b:other});}}}
            if let Some(max_id)=self.realities.iter().map(|r|r.id).max(){self.next_id=self.next_id.max(max_id+1);}
            if self.realities.is_empty(){return Err("O banco não contém realidades.".into());}
            let _=imported_ids;
            Ok(())
        })();
        match result {Ok(())=>{self.dirty=true;self.save();self.status="Sincronização concluída · dados do app enviados e entradas novas do Notion importadas.".into();},Err(e)=>self.status=format!("Falha na sincronização com Notion: {e}")}
    }
    fn camera_center(&self)->[f32;3] { self.camera_center }
    fn project_point(&self, x:f32, y:f32, z:f32, rect:Rect) -> (Pos2,f32) {
        let c=self.camera_center;
        let sx=rect.width()/2.0; let sy=rect.height()/2.0;
        match self.view_mode {
            ViewMode::TwoD => (Pos2::new(rect.center().x+(x-c[0])*self.zoom,rect.center().y+(y-c[1])*self.zoom),self.zoom),
            ViewMode::XY => (Pos2::new(rect.center().x+(x-c[0])*self.zoom,rect.center().y-(y-c[1])*self.zoom),self.zoom),
            ViewMode::XZ => (Pos2::new(rect.center().x+(x-c[0])*self.zoom,rect.center().y-(z-c[2])*self.zoom),self.zoom),
            ViewMode::ZY => (Pos2::new(rect.center().x+(z-c[2])*self.zoom,rect.center().y-(y-c[1])*self.zoom),self.zoom),
            mode => {
                let (yaw,pitch)=if mode==ViewMode::TwoHalfD {(-0.28,-0.60)} else {(self.camera_yaw,self.camera_pitch)};
                let xx=x-c[0];let yy=y-c[1];let zz=z-c[2];
                let (cy,syaw)=(yaw.cos(),yaw.sin());let(cp,sp)=(pitch.cos(),pitch.sin());
                let xr=xx*cy-zz*syaw;let zr=xx*syaw+zz*cy;
                let yr=yy*cp-zr*sp;let zf=yy*sp+zr*cp;
                let scale=(510.0/(510.0+zf).max(80.0))*self.zoom;
                (Pos2::new(rect.center().x+xr*scale,rect.center().y-yr*scale),scale)
            }
        }
    }
    fn keep_selected_visible(&mut self, rect:Rect) {
        let Some(n)=self.realities.iter().find(|n|n.id==self.selected) else{return;};
        let seed=[n.x,n.y,n.z];let (p,_)=self.project_point(n.x,n.y,n.z,rect);let margin=56.0;
        if p.x<rect.left()+margin || p.x>rect.right()-margin || p.y<rect.top()+margin || p.y>rect.bottom()-margin {
            let target=Pos2::new(p.x.clamp(rect.left()+margin,rect.right()-margin),p.y.clamp(rect.top()+margin,rect.bottom()-margin));
            let world=self.screen_to_world(target,seed,rect);
            let axes=match self.view_mode {ViewMode::XZ=>[0,2],ViewMode::ZY=>[2,1],_=>[0,1]};
            for axis in axes {self.camera_center[axis]+=seed[axis]-world[axis];}
        }
    }
    fn screen_to_world(&self, pos:Pos2, seed:[f32;3], rect:Rect)->[f32;3] {
        let mut out=seed;
        let (a,b)=match self.view_mode {ViewMode::XZ=>(0,2),ViewMode::ZY=>(2,1),_=>(0,1)};
        for _ in 0..12 {
            let (p,_)=self.project_point(out[0],out[1],out[2],rect);
            let mut wa=out;wa[a]+=0.5;let (pa,_)=self.project_point(wa[0],wa[1],wa[2],rect);
            let mut wb=out;wb[b]+=0.5;let (pb,_)=self.project_point(wb[0],wb[1],wb[2],rect);
            let j00=(pa.x-p.x)*2.0;let j10=(pa.y-p.y)*2.0;let j01=(pb.x-p.x)*2.0;let j11=(pb.y-p.y)*2.0;
            let det=j00*j11-j01*j10;if det.abs()<0.0001{break;}
            let ex=pos.x-p.x;let ey=pos.y-p.y;
            out[a]+=(j11*ex-j01*ey)/det;out[b]+=(-j10*ex+j00*ey)/det;
        }
        out
    }
    fn draw_graph(&mut self, ui: &mut egui::Ui, ctx:&egui::Context) -> Rect {
        ui.horizontal_wrapped(|ui|{
            ui.label(egui::RichText::new("Vista").color(INK).strong());
            let mut view_changed=false;
            egui::ComboBox::from_id_salt("map-view-mode").selected_text(self.view_mode.label()).show_ui(ui,|ui|{
                for mode in [ViewMode::TwoD,ViewMode::TwoHalfD,ViewMode::ThreeD,ViewMode::XY,ViewMode::XZ,ViewMode::ZY] {
                    view_changed|=ui.selectable_value(&mut self.view_mode,mode,mode.label()).changed();
                }
            });
            if view_changed {if let Some(n)=self.realities.iter().find(|n|n.id==self.selected){self.camera_center=[n.x,n.y,n.z];}}
            if ui.button("−").on_hover_text("Diminuir zoom").clicked(){self.zoom=(self.zoom/1.15).clamp(0.12,4.0);}
            if ui.button(format!("{}%",(self.zoom*100.0).round() as i32)).on_hover_text("Zoom atual").clicked(){self.zoom=1.0;}
            if ui.button("+").on_hover_text("Aumentar zoom").clicked(){self.zoom=(self.zoom*1.15).clamp(0.12,4.0);}
            if ui.button("Resetar vista").clicked(){self.zoom=1.0;self.camera_yaw=-0.20;self.camera_pitch=-0.24;self.camera_center=[0.0;3];}
            if ui.button(if self.fullscreen{"Sair da tela cheia"}else{"Tela cheia"}).clicked(){self.fullscreen=!self.fullscreen;ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));}
            let n=self.realities.iter().find(|r|r.id==self.selected);
            if let Some(n)=n {ui.label(egui::RichText::new(format!("X {:+.0} · Y {:+.0} · Z {:+.0}",n.x,n.y,n.z)).monospace().small().color(INK));}
        });
        let (response,painter)=ui.allocate_painter(ui.available_size().max(Vec2::splat(180.0)),Sense::click_and_drag());
        let rect=response.rect;painter.rect_filled(rect,0.0,BG);
        let step=(44.0/self.zoom).max(10.0);let span=(rect.width().max(rect.height())/self.zoom/step).ceil() as i32+3;
        let c=self.camera_center;
        let gx=(c[0]/step).round()*step;let gy=(c[1]/step).round()*step;let gz=(c[2]/step).round()*step;
        let grid_color=Color32::from_rgba_unmultiplied(38,38,38,55);
        let mut label_x=Vec::new();let mut label_y=Vec::new();let mut label_z=Vec::new();
        for i in -span..=span {let d=i as f32*step;
            if matches!(self.view_mode,ViewMode::TwoD|ViewMode::XY|ViewMode::ThreeD|ViewMode::TwoHalfD){
                let(p1,_)=self.project_point(gx+d,gy-rect.height()/self.zoom,0.0,rect);let(p2,_)=self.project_point(gx+d,gy+rect.height()/self.zoom,0.0,rect);painter.line_segment([p1,p2],Stroke::new(1.0,grid_color));
                let(p1,_)=self.project_point(gx-rect.width()/self.zoom,gy+d,0.0,rect);let(p2,_)=self.project_point(gx+rect.width()/self.zoom,gy+d,0.0,rect);painter.line_segment([p1,p2],Stroke::new(1.0,grid_color));
                if i!=0 && i%2==0 {label_x.push((gx+d,(gx+d).round() as i32));label_y.push((gy+d,(gy+d).round() as i32));}
            }
            if matches!(self.view_mode,ViewMode::XZ|ViewMode::ThreeD|ViewMode::TwoHalfD){
                let(p1,_)=self.project_point(gx-rect.width()/self.zoom,gy,gz+d,rect);let(p2,_)=self.project_point(gx+rect.width()/self.zoom,gy,gz+d,rect);painter.line_segment([p1,p2],Stroke::new(1.0,grid_color));
                let(p1,_)=self.project_point(gx+d,gy,gz-rect.height()/self.zoom,rect);let(p2,_)=self.project_point(gx+d,gy,gz+rect.height()/self.zoom,rect);painter.line_segment([p1,p2],Stroke::new(1.0,grid_color));
                if i!=0 && i%2==0 {label_z.push((gz+d,(gz+d).round() as i32));}
            }
            if self.view_mode==ViewMode::ZY {
                let(p1,_)=self.project_point(gx,gy-rect.height()/self.zoom,gz+d,rect);let(p2,_)=self.project_point(gx,gy+rect.height()/self.zoom,gz+d,rect);painter.line_segment([p1,p2],Stroke::new(1.0,grid_color));
                let(p1,_)=self.project_point(gx,gy+d,gz-rect.width()/self.zoom,rect);let(p2,_)=self.project_point(gx,gy+d,gz+rect.width()/self.zoom,rect);painter.line_segment([p1,p2],Stroke::new(1.0,grid_color));
                if i!=0 && i%2==0 {label_z.push((gz+d,(gz+d).round() as i32));label_y.push((gy+d,(gy+d).round() as i32));}
            }
        }
        let axis_stroke=|c|Stroke::new(2.0,c);
        for (axis,color,negative,positive) in [
            ("X",CORAL,[-rect.width()/self.zoom,0.0,0.0],[rect.width()/self.zoom,0.0,0.0]),
            ("Y",GREEN,[0.0,-rect.height()/self.zoom,0.0],[0.0,rect.height()/self.zoom,0.0]),
            ("Z",Color32::from_rgb(44,116,141),[0.0,0.0,-rect.width()/self.zoom],[0.0,0.0,rect.width()/self.zoom])
        ] {
            let visible=match axis {"X"=>matches!(self.view_mode,ViewMode::TwoD|ViewMode::XY|ViewMode::XZ|ViewMode::ThreeD|ViewMode::TwoHalfD),"Y"=>matches!(self.view_mode,ViewMode::TwoD|ViewMode::XY|ViewMode::ZY|ViewMode::ThreeD|ViewMode::TwoHalfD),_=>matches!(self.view_mode,ViewMode::XZ|ViewMode::ZY|ViewMode::ThreeD|ViewMode::TwoHalfD)};
            if !visible {continue;}
            let neg=[negative[0],negative[1],negative[2]];let pos=[positive[0],positive[1],positive[2]];
            let(p1,_)=self.project_point(neg[0],neg[1],neg[2],rect);let(p2,_)=self.project_point(pos[0],pos[1],pos[2],rect);painter.line_segment([p1,p2],axis_stroke(color));
            let anchor=match axis {"X"=>[c[0]+step*3.0,c[1],c[2]],"Y"=>[c[0],c[1]+step*3.0,c[2]],_=>[c[0],c[1],c[2]+step*3.0]};let(ap,_)=self.project_point(anchor[0],anchor[1],anchor[2],rect);painter.text(ap,Align2::CENTER_CENTER,axis,FontId::proportional(14.0),color);
        }
        let(o,_)=self.project_point(0.0,0.0,0.0,rect);painter.circle_filled(o,3.5,INK);
        let label_color=Color32::from_rgb(45,43,37);let font=FontId::monospace(12.0);
        for (value,v) in label_x {let(p,_)=self.project_point(value,c[1],c[2],rect);painter.text(p+Vec2::new(0.0,12.0),Align2::CENTER_TOP,format!("{v:+}"),font.clone(),label_color);}
        for (value,v) in label_y {let(p,_)=self.project_point(c[0],value,c[2],rect);painter.text(p+Vec2::new(15.0,0.0),Align2::LEFT_CENTER,format!("{v:+}"),font.clone(),label_color);}
        for (value,v) in label_z {let(p,_)=self.project_point(c[0],c[1],value,rect);painter.text(p+Vec2::new(11.0,-8.0),Align2::LEFT_CENTER,format!("{v:+}"),font.clone(),label_color);}
        for link in &self.links {if let (Some(a),Some(b))=(self.realities.iter().find(|n|n.id==link.a),self.realities.iter().find(|n|n.id==link.b)) {let(pa,_)=self.project_point(a.x,a.y,a.z,rect);let(pb,_)=self.project_point(b.x,b.y,b.z,rect);painter.line_segment([pa,pb],Stroke::new(2.0,INK));}}
        let angle=self.animation_start.elapsed().as_secs_f32()*0.22;
        for reality in &self.realities {let(pos,scale)=self.project_point(reality.x,reality.y,reality.z,rect);let(count,points,layers,color)=self.star_stats(reality.id);let radius=(15.0+count as f32*2.6)*scale;
            Self::draw_star(&painter,pos,radius,points,layers,color,angle+reality.id as f32*0.19,reality.id==self.selected);
            let label=if reality.main{format!("{} · Linha Principal",reality.name)}else{reality.name.clone()};painter.text(pos+Vec2::new(radius+8.0,-4.0),Align2::LEFT_BOTTOM,label,FontId::proportional(14.0*scale.max(0.7)),INK);
            painter.text(pos+Vec2::new(radius+8.0,11.0),Align2::LEFT_TOP,format!("{count} laços"),FontId::proportional(12.0*scale.max(0.8)),INK);
        }
        let pointer=response.interact_pointer_pos();
        if response.drag_started_by(egui::PointerButton::Primary) {if let Some(pos)=pointer {if let Some(n)=self.realities.iter().min_by(|a,b|{let(pa,_)=self.project_point(a.x,a.y,a.z,rect);let(pb,_)=self.project_point(b.x,b.y,b.z,rect);pa.distance(pos).total_cmp(&pb.distance(pos))}) {let(np,_)=self.project_point(n.x,n.y,n.z,rect);if np.distance(pos)<64.0 {self.selected=n.id;self.drag_id=Some(n.id);}}}}
        if response.dragged_by(egui::PointerButton::Primary) {if let (Some(id),Some(pos))=(self.drag_id,pointer) {if let Some(idx)=self.realities.iter().position(|n|n.id==id) {let seed=[self.realities[idx].x,self.realities[idx].y,self.realities[idx].z];let world=self.screen_to_world(pos,seed,rect);self.realities[idx].x=world[0];self.realities[idx].y=world[1];self.realities[idx].z=world[2];self.realities[idx].manual=true;self.dirty=true;}}}
        if response.drag_stopped_by(egui::PointerButton::Primary) {if self.drag_id.take().is_some(){self.dirty=true;}}
        if response.clicked() {if let Some(pos)=pointer {if let Some(n)=self.realities.iter().min_by(|a,b|{let(pa,_)=self.project_point(a.x,a.y,a.z,rect);let(pb,_)=self.project_point(b.x,b.y,b.z,rect);pa.distance(pos).total_cmp(&pb.distance(pos))}) {let(np,_)=self.project_point(n.x,n.y,n.z,rect);if np.distance(pos)<64.0 {self.selected=n.id;}}}}
        if response.dragged_by(egui::PointerButton::Secondary) {
            let delta=response.drag_delta();
            if self.view_mode==ViewMode::ThreeD {self.camera_yaw+=delta.x*0.006;self.camera_pitch=(self.camera_pitch+delta.y*0.006).clamp(-1.2,1.2);}
            else if self.view_mode==ViewMode::TwoHalfD {self.camera_yaw+=delta.x*0.003;self.camera_pitch=(self.camera_pitch+delta.y*0.003).clamp(-1.0,-0.25);}
        }
        if response.hovered() {let(delta,ctrl)=ui.input(|i|(i.raw_scroll_delta,i.modifiers.ctrl||i.modifiers.command));if ctrl || !matches!(self.view_mode,ViewMode::ThreeD|ViewMode::TwoHalfD){if delta.y!=0.0{self.zoom=(self.zoom*(-delta.y*0.002).exp()).clamp(0.12,4.0);}}else if delta!=Vec2::ZERO{self.camera_yaw+=delta.x*0.0045;self.camera_pitch=(self.camera_pitch+delta.y*0.0045).clamp(-1.2,1.2);}}
        self.keep_selected_visible(rect);
        rect
    }
    fn black_bar(ui: &mut egui::Ui, title: &str, trailing: impl FnOnce(&mut egui::Ui)) -> f32 {
        let response = egui::Frame::new().fill(INK).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.horizontal(|ui| { ui.label(egui::RichText::new(title).color(PALE).size(18.0).strong()); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), trailing); });
        });
        response.response.rect.height()
    }
    fn panel_frame<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)->R) -> R {
        egui::Frame::new().fill(BG).stroke(Stroke::new(2.0_f32,INK)).inner_margin(8.0).show(ui, add).inner
    }
    fn creation_panel(&mut self, ui: &mut egui::Ui) -> f32 {
        let title_height = Self::black_bar(ui,"Cria uma nova realidade",|_|{});
        let panel = egui::Frame::new().fill(BG).stroke(Stroke::new(2.0_f32,INK)).inner_margin(8.0).show(ui, |ui| {
            let available_width = ui.available_width();
            ui.set_min_width(available_width);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing=Vec2::new(5.0,3.0);
                let total=ui.available_width();
                let action_width=170.0_f32.min(total*0.40).max(145.0);
                let form_width=(total-action_width-8.0).max(120.0);
                let panel_height=ui.available_height();
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(Vec2::new(form_width,panel_height),egui::Layout::top_down(egui::Align::Min),|left|{
                        left.label(egui::RichText::new("Nome (opcional)").color(INK).size(19.0));
                        left.add(egui::TextEdit::singleline(&mut self.create_name).font(egui::TextStyle::Body).hint_text("Exemplo").background_color(BG));
                        left.label(egui::RichText::new("Evento Nexus").color(INK).size(19.0));
                        left.add(egui::TextEdit::multiline(&mut self.create_event).font(egui::TextStyle::Body).desired_rows(2).hint_text("Exemplo").background_color(BG));
                        left.label(egui::RichText::new("Distância").color(INK).size(18.0));
                        left.horizontal(|ui| {for (i,label) in ["Perto","Médio","Longe"].iter().enumerate(){
                            let selected=self.create_distance as usize==i;
                            let button=egui::Button::new(egui::RichText::new(*label).color(INK).size(16.0)).fill(if selected{ORANGE}else{BG}).stroke(Stroke::new(1.0_f32,INK));
                            if ui.add(button).clicked(){self.create_distance=i as u8;}
                        }});
                        left.label(egui::RichText::new("Conectar a quais realidades?").color(INK).size(17.0));
                        egui::ScrollArea::vertical().max_height(105.0).show(left,|ui|{
                            for n in &self.realities {let mut checked=self.create_links.contains(&n.id);if ui.checkbox(&mut checked,egui::RichText::new(&n.name).size(16.0)).changed(){if checked{self.create_links.insert(n.id);}else{self.create_links.remove(&n.id);}}}
                        });
                    });
                    ui.allocate_ui_with_layout(Vec2::new(action_width,panel_height),egui::Layout::top_down(egui::Align::Center),|right|{
                        right.label(egui::RichText::new("Tem certeza?").color(INK).size(18.0));
                        let big=egui::Button::new(egui::RichText::new("Big\nBang!").color(PALE).size(28.0).strong()).fill(GREEN).stroke(Stroke::new(2.0_f32,INK)).min_size(Vec2::new(action_width-12.0,92.0));
                        if right.add(big).clicked(){if self.confirm_create{self.create_reality();self.confirm_create=false;}else{self.confirm_create=true;self.status="Confirme no botão verde ou cancele em Ainda não.".into();}}
                        let cancel=egui::Button::new(egui::RichText::new(if self.confirm_create{"Confirmar Big Bang"}else{"Ainda não"}).color(PALE).size(16.0)).fill(RED).stroke(Stroke::new(2.0_f32,INK)).min_size(Vec2::new(action_width-12.0,42.0));
                        if right.add(cancel).clicked(){self.confirm_create=false;self.status="Criação cancelada · seus campos foram mantidos.".into();}
                    });
                });
            });
        });
        title_height + panel.response.rect.height()
    }
    fn details_panel(&mut self, ui: &mut egui::Ui, matching_total_height: f32) {
        let idx=self.realities.iter().position(|r|r.id==self.selected).unwrap_or(0);
        let name=self.realities[idx].name.clone(); let event=self.realities[idx].event.clone();
        let (count,points,layers,_)=self.star_stats(self.selected);
        let order=match (layers,points) { (1,_)=>"simples",(2,_)=>"duplas",(3,_)=>"triplas",(4,_)=>"quádruplas",_=>"multicamadas" };
        Self::panel_frame(ui, |ui| {
            // Match the full creation column height, including its black title bar.
            // The frame adds 20 points of padding and outline around its content.
            ui.set_min_height((matching_total_height - 20.0).max(120.0));
            ui.columns(2, |cols| {
                let left=&mut cols[0];
                left.label(egui::RichText::new("Descrição da Realidade").color(INK).size(22.0).strong().underline());
                left.add_space(6.0); left.label(egui::RichText::new(event).color(INK).size(15.0));
                left.add_space(8.0);
                left.label(egui::RichText::new(format!("{points} pontas {order} · {count} laços · {layers} {}",if layers==1{"camada"}else{"camadas"})).color(MUTED).small());
                left.add_space(6.0);
                for (tab,label,color) in [(DetailTab::Forma,"Forma",CORAL),(DetailTab::Timeline,"Linha do Tempo",ORANGE),(DetailTab::Conexoes,"Conexões",GREEN)] {
                    let selected=self.detail_tab==tab;
                    let button=egui::Button::new(egui::RichText::new(label).color(INK).size(17.0).strong()).fill(color).stroke(Stroke::new(if selected {2.0_f32}else{1.0_f32},INK)).min_size(Vec2::new(130.0,42.0));
                    if left.add(button).clicked(){self.detail_tab=tab;}
                }
                let right=&mut cols[1];
                Self::black_bar(right,"Informações da Realidade",|ui| { ui.label(egui::RichText::new(&name).color(PALE).size(14.0)); });
                match self.detail_tab {
                    DetailTab::Forma => Self::panel_frame(right,|ui| {
                        if self.editing_reality {
                            ui.heading(egui::RichText::new("Editar realidade").color(INK));
                            ui.label("Nome");ui.add(egui::TextEdit::singleline(&mut self.edit_name).background_color(BG));
                            ui.label("Evento Nexus");ui.add(egui::TextEdit::multiline(&mut self.edit_event).desired_rows(3).background_color(BG));
                            if !self.realities[idx].main {
                                ui.label("Distância da Linha Principal");
                                ui.horizontal(|ui|{for (i,label) in ["Perto","Médio","Longe"].iter().enumerate(){
                                    let selected=self.edit_distance as usize==i;
                                    let button=egui::Button::new(egui::RichText::new(*label).color(INK)).fill(if selected{ORANGE}else{BG}).stroke(Stroke::new(1.0_f32,INK));
                                    if ui.add(button).clicked(){self.edit_distance=i as u8;}
                                }});
                            } else {ui.label("A Linha Principal permanece como referência do mapa.");}
                            ui.horizontal(|ui|{
                                if ui.button("Salvar alterações").clicked(){self.save_reality_edit();}
                                if ui.button("Cancelar edição").clicked(){self.editing_reality=false;self.status="Edição cancelada.".into();}
                            });
                        } else {
                            ui.label(egui::RichText::new(&name).color(INK).size(19.0).strong());
                            ui.label(egui::RichText::new(if self.realities[idx].main {"Linha Principal · referência comparativa".to_owned()} else {format!("Distância: {}",["Perto","Médio","Longe"][self.realities[idx].distance.min(2) as usize])}).color(MUTED));
                            ui.label(egui::RichText::new(format!("Cor da estrela: {}",COLOR_NAMES[count.min(6)])).color(PALETTE[count.min(6)]));
                            ui.label(egui::RichText::new("A estrela cresce, ganha pontas e muda de cor conforme os laços.").color(INK));
                            ui.horizontal_wrapped(|ui|{
                                if ui.button("Editar realidade").clicked(){self.begin_edit_reality();}
                                if !self.realities[idx].main && ui.button("Excluir realidade").clicked(){self.confirm_delete=true;self.editing_reality=false;}
                            });
                            if self.confirm_delete {
                                ui.colored_label(RED,format!("Excluir ‘{name}’ e todos os laços ligados a ela?").to_string());
                                ui.horizontal(|ui|{
                                    if ui.button("Sim, excluir").clicked(){self.delete_selected_reality();}
                                    if ui.button("Cancelar").clicked(){self.confirm_delete=false;}
                                });
                            }
                        }
                    }),
                    DetailTab::Timeline => Self::panel_frame(right,|ui| {
                        ui.heading(egui::RichText::new(format!("Linha do Tempo · {name}")).color(INK));
                        ui.label("Marco temporal"); ui.add(egui::TextEdit::singleline(&mut self.timeline_when).hint_text("Ex.: Ano 2042").background_color(BG));
                        ui.label("Título"); ui.add(egui::TextEdit::singleline(&mut self.timeline_title).hint_text("Título do acontecimento").background_color(BG));
                        ui.label("Acontecimento"); ui.add(egui::TextEdit::multiline(&mut self.timeline_description).desired_rows(2).hint_text("Descreva o acontecimento").background_color(BG));
                        if ui.button("＋ Adicionar acontecimento").clicked(){self.add_timeline_event();}
                        let events=self.realities[idx].timeline.clone(); let mut remove=None;let mut swap=None;
                        egui::ScrollArea::vertical().max_height(165.0).show(ui,|ui|{
                            for (i,e) in events.iter().enumerate(){ui.group(|ui|{
                                ui.colored_label(GREEN,&e.when);ui.strong(&e.title);ui.label(&e.description);
                                ui.horizontal(|ui|{if ui.add_enabled(i>0,egui::Button::new("↑")).clicked(){swap=Some((i,i-1));}if ui.add_enabled(i+1<events.len(),egui::Button::new("↓")).clicked(){swap=Some((i,i+1));}if ui.button("Remover").clicked(){remove=Some(i);}});
                            });}
                        });
                        if let Some(i)=remove{self.realities[idx].timeline.remove(i);self.dirty=true;} if let Some((a,b))=swap{self.realities[idx].timeline.swap(a,b);self.dirty=true;}
                    }),
                    DetailTab::Conexoes => Self::panel_frame(right,|ui| {
                        ui.heading(egui::RichText::new("Conexões diretas").color(INK));
                        let others:Vec<(u64,String)>=self.realities.iter().filter(|r|r.id!=self.selected).map(|r|(r.id,r.name.clone())).collect();
                        if others.is_empty(){ui.label("Crie outra realidade para começar a conectar mundos.");}
                        let mut changes=Vec::new();for (id,n) in others{let mut checked=self.has_link(self.selected,id);if ui.checkbox(&mut checked,n).changed(){changes.push((id,checked));}}
                        for (other,enabled) in changes{self.links.retain(|l|!((l.a==self.selected&&l.b==other)||(l.a==other&&l.b==self.selected)));if enabled{self.links.push(Link{a:self.selected,b:other});}self.dirty=true;}
                    }),
                }
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
        self.poll_update_check();
        if self.fullscreen && ctx.input(|i|i.key_pressed(egui::Key::Escape)){self.fullscreen=false;ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));}
        if self.view_mode.is_face() && !ctx.wants_keyboard_input() {
            let (dir,shift)=ctx.input(|i| {
                let shift=i.modifiers.shift;
                let key=[(egui::Key::ArrowLeft,[-1.0,0.0]),(egui::Key::ArrowRight,[1.0,0.0]),(egui::Key::ArrowUp,[0.0,1.0]),(egui::Key::ArrowDown,[0.0,-1.0])].into_iter().find_map(|(k,d)|if i.key_pressed(k){Some(d)}else{None});
                (key,shift)
            });
            if let Some([dx,dy])=dir {
                let amount=if shift{22.0}else{8.0};
                if let Some(idx)=self.realities.iter().position(|n|n.id==self.selected){
                    {let n=&mut self.realities[idx];match self.view_mode{ViewMode::XY=>{n.x+=dx*amount;n.y+=dy*amount},ViewMode::XZ=>{n.x+=dx*amount;n.z+=dy*amount},ViewMode::ZY=>{n.z+=dx*amount;n.y+=dy*amount},_=>{}}n.manual=true;}
                    let n=&self.realities[idx];let threshold=300.0/self.zoom;
                    let axes=match self.view_mode{ViewMode::XZ=>[(0,n.x),(2,n.z)],ViewMode::ZY=>[(2,n.z),(1,n.y)],_=>[(0,n.x),(1,n.y)]};
                    for (axis,value) in axes {let offset=value-self.camera_center[axis];if offset.abs()>threshold{self.camera_center[axis]=value-offset.signum()*threshold*0.72;}}
                    self.dirty=true;
                }
            }
        }
        let now=Instant::now();let dt=now.duration_since(self.last_frame).as_secs_f32().min(0.05);self.last_frame=now;
        egui::TopBottomPanel::top("top").frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(10,8))).show(ctx,|ui|{
            egui::Frame::new().fill(INK).inner_margin(egui::Margin::symmetric(12,8)).show(ui,|ui|{ui.horizontal(|ui|{
                ui.label(egui::RichText::new("ENTRE LINHAS").color(PALE).size(23.0).strong());ui.label(egui::RichText::new("Atlas de realidades").color(PALE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.button(egui::RichText::new(if self.update_info.is_some(){"Atualização disponível"}else if self.update_checking{"Verificando…"}else{"Verificar atualizações"}).color(INK)).clicked(){self.update_window_open=true;if self.update_info.is_none()&&!self.update_checking{self.begin_update_check();}}if ui.button(egui::RichText::new("Sincronizar Notion").color(INK)).clicked(){self.sync_notion();}if ui.button(egui::RichText::new(if self.notion_connected{"Notion ⚙"}else{"Conectar Notion"}).color(INK)).clicked(){self.notion_setup_open=true;}if ui.button(egui::RichText::new("Salvar agora").color(INK)).clicked(){self.dirty=true;self.save();}ui.label(egui::RichText::new(&self.status).color(PALE).size(14.0));});
            });});
        });
        if self.update_window_open {
            egui::Window::new("Atualização do Entre Linhas").collapsible(false).resizable(false).show(ctx,|ui|{
                if let Some(info)=self.update_info.as_ref(){
                    ui.heading(format!("A versão {} está disponível",info.version));
                    ui.label(format!("Versão instalada: {}",env!("CARGO_PKG_VERSION")));
                    ui.label("O download abre no navegador. Depois de baixar, feche o Entre Linhas e execute o instalador para atualizar. Seus dados locais e a credencial do Notion ficam separados do programa.");
                    if ui.button("Baixar instalador").clicked(){ctx.open_url(egui::OpenUrl::new_tab(info.installer_url.clone()));}
                    ui.hyperlink_to("Ver notas e releases",&info.release_url);
                }else{ui.label(&self.update_message);}
                if ui.button("Fechar").clicked(){self.update_window_open=false;}
            });
        }
        if self.notion_setup_open {
            egui::Window::new("Conectar ao Notion") .collapsible(false).resizable(false).show(ctx,|ui|{
                ui.label("1. Crie uma integração interna e habilite leitura e escrita de conteúdo.");
                ui.hyperlink_to("Abrir integrações do Notion","https://www.notion.so/my-integrations");
                ui.label("2. No Notion, compartilhe o banco abaixo com a integração criada.");
                ui.hyperlink_to("Abrir banco Entre Linhas — Realidades",NOTION_DATABASE_URL);
                ui.label("3. Cole o token interno da integração aqui. Ele fica no Cofre de Credenciais do Windows, não no projeto.");
                ui.add(egui::TextEdit::singleline(&mut self.notion_token_input).password(true).hint_text("ntn_…").desired_width(330.0));
                ui.horizontal(|ui|{
                    if ui.button("Guardar token").clicked(){self.save_notion_token();}
                    if ui.button("Cancelar").clicked(){self.notion_setup_open=false;self.notion_token_input.clear();}
                    if self.notion_connected && ui.button("Desconectar").clicked(){
                        match Self::notion_entry().and_then(|entry|entry.delete_credential().map_err(|e|format!("Cofre do Windows: {e}"))){Ok(())=>{self.notion_connected=false;self.status="Token removido do Cofre do Windows.".into();},Err(e)=>self.status=format!("Não consegui remover o token: {e}")}
                    }
                });
                ui.label(egui::RichText::new("Não cole o token neste chat. O banco recebe uma cópia das realidades ao sincronizar; para IDs já existentes, prevalecem os dados deste app.").color(MUTED).small());
            });
        }
        let mut graph_rect=Rect::NOTHING;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(10,4))).show(ctx,|ui|{
            let available=ui.available_size();let top_h=(available.y*0.48).clamp(210.0,360.0);let gap=10.0;let left_w=(available.x*0.62).max(260.0);let right_w=(available.x-left_w-gap).max(170.0);
            ui.horizontal_top(|ui|{
                ui.allocate_ui_with_layout(Vec2::new(left_w,top_h),egui::Layout::top_down(egui::Align::Min),|ui|{
                    Self::black_bar(ui,"Mapa Rizomático",|ui|{ui.label(egui::RichText::new(format!("Realidades: {} · Laços: {}",self.realities.len(),self.links.len())).color(PALE).small());});
                    let inner=ui.available_size();let frame=egui::Frame::new().fill(BG).stroke(Stroke::new(2.0_f32,INK)).inner_margin(3.0).show(ui,|ui|{graph_rect=self.draw_graph(ui,ctx);});let _=frame;let _=inner;
                });
                ui.add_space(gap);
                ui.allocate_ui_with_layout(Vec2::new(right_w,top_h),egui::Layout::top_down(egui::Align::Min),|ui|{
                    Self::black_bar(ui,"Constelação",|ui|{ui.label(egui::RichText::new(format!("Realidades: {}",self.realities.len())).color(PALE).small());});
                    Self::panel_frame(ui,|ui|{egui::ScrollArea::vertical().max_height(top_h-45.0).show(ui,|ui|{
                        let mut chosen=None;for r in &self.realities{let count=self.connections(r.id);let label=if r.main{format!("✦  {}",r.name)}else{format!("✦  {}  ·  {count} laços",r.name)};if ui.selectable_label(r.id==self.selected,egui::RichText::new(label).color(INK).size(16.0)).clicked(){chosen=Some(r.id);}}
                        if let Some(id)=chosen{self.selected=id;if let Some(n)=self.realities.iter().find(|n|n.id==id){self.camera_center=[n.x,n.y,n.z];}}
                    });});
                });
            });
            ui.add_space(8.0);
            let bottom_h=(ui.available_height()).max(180.0);let col_gap=10.0;let create_w=(available.x*0.51).max(280.0);let detail_w=(available.x-create_w-col_gap).max(260.0);
            ui.horizontal_top(|ui|{
                let mut creation_total_height = 0.0;
                ui.allocate_ui_with_layout(Vec2::new(create_w,bottom_h),egui::Layout::top_down(egui::Align::Min),|ui|{
                    egui::ScrollArea::vertical().id_salt("creation-panel-scroll").show(ui,|ui|creation_total_height=self.creation_panel(ui));
                });
                ui.add_space(col_gap);
                ui.allocate_ui_with_layout(Vec2::new(detail_w,bottom_h),egui::Layout::top_down(egui::Align::Min),|ui|{
                    egui::ScrollArea::vertical().id_salt("details-panel-scroll").show(ui,|ui|self.details_panel(ui,creation_total_height));
                });
            });
        });
        self.step_physics(dt,graph_rect);
        if self.dirty{self.save();}
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }
    fn on_exit(&mut self,_gl:Option<&eframe::glow::Context>){self.dirty=true;self.save();}
}
fn main()->eframe::Result<()>{
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1320.0,900.0]).with_min_inner_size([900.0,650.0]).with_title("Entre Linhas — Atlas de realidades"),..Default::default()};
    eframe::run_native("Entre Linhas",options,Box::new(|cc|{
        App::configure_font(&cc.egui_ctx);
        Ok(Box::new(App::new()))
    }))
}

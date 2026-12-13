//! Accessibility tree for the shell.
//!
//! The shell paints its controls with a painter, so egui has no widgets to describe. This module
//! builds the tree from the same state the painter reads: role, label, value, enabled and state
//! for every control. `xtask a11y` prints it. It is not yet sent to an OS screen reader.

use crate::geometry::{DetailPage, Screen};
use crate::shell::Shell;

/// What a node is, in the terms a screen reader uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Window,
    Group,
    Button,
    Toggle,
    Slider,
    Text,
    TextField,
    List,
    ListItem,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Window => "window",
            Role::Group => "group",
            Role::Button => "button",
            Role::Toggle => "toggle",
            Role::Slider => "slider",
            Role::Text => "text",
            Role::TextField => "textfield",
            Role::List => "list",
            Role::ListItem => "listitem",
        }
    }
}

/// One node of the tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub role: Role,
    pub label: String,
    pub value: Option<String>,
    pub enabled: bool,
    pub selected: bool,
    pub pressed: bool,
    pub children: Vec<Node>,
}

impl Node {
    pub fn new(role: Role, label: impl Into<String>) -> Self {
        Self {
            role,
            label: label.into(),
            value: None,
            enabled: true,
            selected: false,
            pressed: false,
            children: Vec::new(),
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn pressed(mut self, on: bool) -> Self {
        self.pressed = on;
        self
    }

    pub fn child(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = Node>) -> Self {
        self.children.extend(children);
        self
    }

    /// Text form, one node per line, two spaces per level.
    pub fn dump(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out
    }

    fn write(&self, out: &mut String, depth: usize) {
        for _ in 0..depth {
            out.push_str("  ");
        }
        out.push_str(self.role.name());
        out.push_str(" \"");
        out.push_str(&self.label);
        out.push('"');
        if let Some(value) = &self.value {
            out.push_str(" = ");
            out.push_str(value);
        }
        if self.selected {
            out.push_str(" [selected]");
        }
        if self.pressed {
            out.push_str(" [pressed]");
        }
        if !self.enabled {
            out.push_str(" [disabled]");
        }
        out.push('\n');
        for child in &self.children {
            child.write(out, depth + 1);
        }
    }

    /// Every node in the tree, depth first.
    pub fn walk(&self) -> Vec<&Node> {
        let mut out = vec![self];
        for child in &self.children {
            out.extend(child.walk());
        }
        out
    }
}

fn db(value: f32) -> String {
    if value <= 0.0 {
        "-inf dB".to_string()
    } else {
        format!("{:.1} dB", 20.0 * value.log10())
    }
}

/// Build the tree for the current shell state.
pub fn tree(shell: &Shell) -> Node {
    let state = shell.set.state();
    let mut root = Node::new(Role::Window, "Able-ton");

    let mut bar = Node::new(Role::Group, "Control Bar")
        .child(Node::new(Role::Button, "Session").selected(shell.screen == Screen::Session))
        .child(Node::new(Role::Button, "Arrangement").selected(shell.screen == Screen::Arrangement))
        .child(Node::new(Role::Slider, "Tempo").value(format!("{:.2} BPM", state.tempo)))
        .child(Node::new(Role::Text, "Time Signature").value("4/4"))
        .child(Node::new(Role::Text, "Scale").value("Off"))
        .child(Node::new(Role::Text, "Position").value(format!(
            "{}.{}.{}.{}",
            shell.time[0], shell.time[1], shell.time[2], shell.time[3]
        )))
        .child(Node::new(Role::Toggle, "Play").pressed(shell.playing))
        .child(Node::new(Role::Button, "Stop"))
        .child(Node::new(Role::Toggle, "Record").pressed(shell.recording))
        .child(Node::new(Role::Toggle, "Metronome").pressed(shell.metronome))
        .child(Node::new(Role::Toggle, "Loop").pressed(state.loop_brace.enabled))
        .child(Node::new(Role::Text, "CPU").value("5%"));
    bar = bar.child(Node::new(Role::Text, "Status").value(shell.status.clone()));
    root = root.child(bar);

    if shell.settings_open {
        let mut settings = Node::new(Role::Group, "Settings");
        for (label, value, _) in shell.settings_rows() {
            settings = settings.child(Node::new(Role::Toggle, label).value(value));
        }
        settings = settings.child(Node::new(Role::Button, "Close"));
        root = root.child(settings);
    }

    if let (Some(output), Some(track)) =
        (shell.routing_menu, state.tracks.get(shell.selected_track))
    {
        let (label, current) = if output {
            ("Output Type", &track.output)
        } else {
            ("Input Type", &track.input)
        };
        root = root.child(
            Node::new(Role::List, label).children(
                shell
                    .routing_options(output)
                    .into_iter()
                    .map(|o| Node::new(Role::ListItem, o.clone()).selected(&o == current)),
            ),
        );
    }

    if shell.browser_open {
        let mut browser = Node::new(Role::Group, "Browser")
            .child(Node::new(Role::TextField, "Search").value(""))
            .child(Node::new(Role::Text, "Pack").value(shell.library_pack_label()))
            .child(
                Node::new(Role::Text, "Tag").value(if shell.library_tag.is_empty() {
                    "All".to_string()
                } else {
                    shell.library_tag.clone()
                }),
            );
        let collections = [
            "Collections",
            "Sounds",
            "Drums",
            "Instruments",
            "Audio Effects",
            "MIDI Effects",
            "Max for Live",
            "Plug-Ins",
            "Samples",
            "Packs",
            "User Library",
            "Current Project",
            "Cloud",
            "Tuning",
            "Groove Pool",
        ];
        browser = browser.child(
            Node::new(Role::List, "Collections").children(
                collections
                    .iter()
                    .map(|name| Node::new(Role::ListItem, *name)),
            ),
        );
        if shell.filter_view_open {
            let mut pack_list = Node::new(Role::List, "Packs");
            for pack in ableton_model::library::packs(&shell.library_all) {
                let count = ableton_model::library::filter_pack(&shell.library_all, &pack).len();
                pack_list = pack_list.child(
                    Node::new(Role::ListItem, pack.clone())
                        .value(format!("{count} items"))
                        .selected(shell.library_pack.as_deref() == Some(pack.as_str())),
                );
            }
            browser = browser.child(pack_list);
        }
        if shell.tag_editor_open {
            let mut tag_list = Node::new(Role::List, "Tags");
            for tag in ableton_model::library::tags(&shell.library_all)
                .iter()
                .take(12)
            {
                let count = shell
                    .library_all
                    .iter()
                    .filter(|i| shell.effective_tags(i).contains(tag))
                    .count();
                tag_list = tag_list.child(
                    Node::new(Role::ListItem, tag.clone())
                        .value(format!("{count} items"))
                        .selected(shell.library_tag.eq_ignore_ascii_case(tag)),
                );
            }
            browser = browser.child(tag_list);
        }
        if !shell.library.is_empty() {
            browser = browser.child(Node::new(Role::List, "User Library").children(
                shell.library.iter().map(|item| {
                    Node::new(Role::ListItem, item.name.clone()).value(item.kind.label())
                }),
            ));
        }
        root = root.child(browser);
    }

    if shell.screen == Screen::Session {
        let mut session = Node::new(Role::Group, "Session");
        for (index, track) in state.tracks.iter().enumerate() {
            let mut slots = Node::new(Role::List, "Clip slots");
            for scene in 0..8u16 {
                let clip = track.clips.get(scene as usize);
                let label = clip
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Empty".into());
                let selected = shell.selected == Some((index as u16, scene));
                let playing = shell.launched == Some((index as u16, scene));
                slots = slots.child(
                    Node::new(Role::ListItem, label)
                        .selected(selected)
                        .pressed(playing)
                        .value(format!("scene {}", scene + 1)),
                );
            }
            let mut group = Node::new(Role::Group, format!("Track {}", track.name))
                .child(
                    Node::new(Role::Button, format!("Track header {}", track.name))
                        .selected(shell.selected_track == index),
                )
                .child(slots);
            group = group.child(Node::new(Role::Button, "Stop clips"));
            session = session.child(group);
        }
        let mut scenes = Node::new(Role::List, "Scenes");
        for scene in 0..8u16 {
            scenes = scenes.child(Node::new(
                Role::Button,
                format!("Launch scene {}", scene + 1),
            ));
        }
        session = session.child(scenes);
        session = session.child(
            Node::new(Role::Group, "Main track")
                .child(Node::new(Role::Slider, "Main volume").value(db(state.main.volume)))
                .child(Node::new(Role::Slider, "Main pan").value(format!("{:.2}", state.main.pan)))
                .child(Node::new(Role::Button, "Unsolo")),
        );
        root = root.child(session);
    }

    if shell.mixer_open {
        let mut mixer = Node::new(Role::Group, "Mixer");
        for track in &state.tracks {
            let mut strip = Node::new(Role::Group, format!("Mixer {}", track.name))
                .child(Node::new(Role::Slider, "Volume").value(db(track.volume)))
                .child(Node::new(Role::Slider, "Pan").value(format!("{:.2}", track.pan)))
                .child(Node::new(Role::Toggle, "Mute").pressed(track.mute))
                .child(Node::new(Role::Toggle, "Solo").pressed(track.solo))
                .child(Node::new(Role::Toggle, "Arm").pressed(track.arm))
                .child(Node::new(Role::Text, "Input").value(track.input.clone()))
                .child(Node::new(Role::Text, "Output").value(track.output.clone()));
            if shell.show_sends {
                for (index, send) in track.sends.iter().enumerate() {
                    let label = if index == 0 { "Send A" } else { "Send B" };
                    strip = strip.child(
                        Node::new(Role::Slider, label)
                            .value(format!("{:.0}%", send.clamp(0.0, 1.0) * 100.0)),
                    );
                }
            }
            if shell.show_device_slots {
                let mut slots = Node::new(Role::List, "Device Slots");
                for device in &track.devices {
                    slots =
                        slots.child(
                            Node::new(Role::ListItem, device.name.clone())
                                .value(if device.bypass { "bypassed" } else { "on" }),
                        );
                }
                strip = strip.child(slots);
            }
            mixer = mixer.child(strip);
        }
        root = root.child(mixer);
    }

    if shell.detail_open {
        let mut detail = Node::new(Role::Group, "Detail View")
            .child(Node::new(Role::Button, "Clip").selected(shell.detail_page == DetailPage::Clip))
            .child(
                Node::new(Role::Button, "Device").selected(shell.detail_page == DetailPage::Device),
            );
        let track = state.tracks.get(shell.selected_track);
        let clip = shell.selected.and_then(|(t, s)| {
            state
                .tracks
                .get(t as usize)
                .and_then(|tr| tr.clips.get(s as usize))
        });
        if shell.detail_page == DetailPage::Clip {
            if let Some(clip) = clip {
                detail = detail
                    .child(Node::new(Role::Text, "Clip name").value(clip.name.clone()))
                    .child(Node::new(Role::Text, "Start").value(format!("{:.2}", clip.start)))
                    .child(Node::new(Role::Text, "End").value(format!("{:.2}", clip.length)))
                    .child(Node::new(Role::Text, "Loop").value("On"))
                    .child(Node::new(Role::Text, "Warp Mode").value(clip.warp_mode.label()))
                    .child(
                        Node::new(Role::Text, "Warp Markers")
                            .value(clip.warp_markers.len().to_string()),
                    )
                    .child(Node::new(Role::Text, "Signature").value("4/4"))
                    .child(
                        Node::new(Role::Text, "Groove").value(if clip.groove_amount > 0.0 {
                            format!("{:.0}%", clip.groove_amount * 100.0)
                        } else {
                            "None".to_string()
                        }),
                    )
                    .child(Node::new(Role::Text, "Scale").value("Off"));
                let mut notes = Node::new(Role::List, "Notes");
                for note in &clip.notes {
                    notes = notes.child(
                        Node::new(Role::ListItem, format!("Note {}", note.pitch)).value(format!(
                            "start {:.2} length {:.2} velocity {}",
                            note.start, note.duration, note.velocity
                        )),
                    );
                }
                detail = detail.child(notes);
                if clip.kind == ableton_model::ClipKind::Step {
                    let mut steps = Node::new(Role::List, "Steps");
                    for (index, step) in clip.steps.iter().enumerate() {
                        let value = match step.pitch {
                            Some(pitch) => format!(
                                "pitch {pitch} velocity {} gate {:.0}% repeat {} chance {:.0}%",
                                step.velocity,
                                step.gate * 100.0,
                                step.repeat,
                                step.chance * 100.0
                            ),
                            None => "rest".to_string(),
                        };
                        steps = steps.child(
                            Node::new(Role::ListItem, format!("Step {}", index + 1)).value(value),
                        );
                    }
                    detail = detail.child(steps);
                }
            } else {
                detail = detail.child(Node::new(Role::Text, "Clip").value("No clip selected"));
            }
        } else {
            let mut devices = Node::new(Role::List, "Devices");
            if let Some(track) = track {
                for (index, device) in track.devices.iter().enumerate() {
                    let mut item = Node::new(Role::ListItem, device.name.clone())
                        .value(if device.bypass { "bypassed" } else { "on" });
                    let sections = ableton_devices::panel_sections(&device.id);
                    if !sections.is_empty() {
                        let page = shell.panel_page(index);
                        let spec = ableton_devices::spec(&device.id);
                        let mut list = Node::new(Role::List, "Sections");
                        for (k, section) in sections.iter().enumerate() {
                            let mut node =
                                Node::new(Role::ListItem, section.name).selected(k == page);
                            if k == page {
                                for &i in section.params {
                                    let Some(param) = spec.and_then(|s| s.params.get(i)) else {
                                        continue;
                                    };
                                    let value =
                                        device.values.get(i).copied().unwrap_or(param.default);
                                    node = node.child(Node::new(Role::Slider, param.name).value(
                                        format!("{value:.2} {}", param.unit).trim_end().to_string(),
                                    ));
                                }
                            }
                            list = list.child(node);
                        }
                        item = item.child(list);
                    }
                    if device.id == "drumrack" {
                        let mut pads = Node::new(Role::List, "Pads");
                        for (_, note, name) in crate::shell::drum_pads(&device.chain) {
                            pads = pads.child(
                                Node::new(Role::ListItem, format!("Pad {note}"))
                                    .value(name.unwrap_or_else(|| "empty".to_string())),
                            );
                        }
                        item = item.child(pads);
                    }
                    devices = devices.child(item);
                }
            }
            detail = detail.child(devices);
            if let Some(track) = track {
                let mut macros = Node::new(Role::List, "Macros");
                for mac in &track.macros {
                    let node = if mac.is_button {
                        Node::new(Role::Toggle, mac.name.clone()).pressed(mac.value > 0.5)
                    } else {
                        Node::new(Role::Slider, mac.name.clone())
                            .value(format!("{:.0}%", mac.value.clamp(0.0, 1.0) * 100.0))
                    };
                    macros = macros.child(node);
                }
                detail = detail.child(macros);
            }
        }
        root = root.child(detail);
    }

    if shell.info_open {
        root = root.child(
            Node::new(Role::Group, "Info View")
                .child(Node::new(Role::Text, "Info").value(shell.info_text.clone())),
        );
    }

    root.child(
        Node::new(Role::Group, "Status Bar")
            .child(Node::new(Role::Text, "Status").value(shell.status.clone())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::Action;
    use ableton_theme::ThemeKind;

    #[test]
    fn every_node_has_a_label_and_a_role() {
        let mut shell = Shell::new(ThemeKind::Dark);
        let track = shell.set.state().tracks[0].id;
        shell.set.add_clip(track, "Loop", 4.0).unwrap();
        shell.apply(Action::SelectSlot { track: 0, scene: 0 });
        shell.apply(Action::LaunchSelected);
        let tree = tree(&shell);
        for node in tree.walk() {
            assert!(!node.label.is_empty(), "node without a label: {node:?}");
        }
        let dump = tree.dump();
        assert!(dump.starts_with("window \"Able-ton\""));
        assert!(dump.contains("slider \"Tempo\" = 120.00 BPM"));
        assert!(dump.contains("listitem \"Loop\""));
        assert!(dump.contains("[pressed]"));
    }

    #[test]
    fn the_tree_follows_the_screen_and_the_selection() {
        let mut shell = Shell::new(ThemeKind::Dark);
        shell.screen = Screen::Arrangement;
        shell.detail_open = false;
        shell.browser_open = false;
        let tree = tree(&shell);
        let labels: Vec<&str> = tree.walk().iter().map(|n| n.label.as_str()).collect();
        assert!(labels.contains(&"Arrangement"));
        assert!(!labels.contains(&"Clip slots"));
        assert!(!labels.contains(&"Search"));
        assert!(labels.contains(&"Mixer"));
    }
}

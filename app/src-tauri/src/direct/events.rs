//
//  events.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::*;

const APPEAR: &str = "c:objc(cs)UIViewController(im)viewDidAppear:";
const SELECT: &str = "c:objc(pl)UITableViewDelegate(im)tableView:didSelectRowAtIndexPath:";
pub(super) const DELEGATE: &str = "c:objc(cs)UITableView(im)setDelegate:";
pub(super) const BUTTON: &str = "c:objc(cs)UIControl(im)addTarget:action:forControlEvents:";
pub(super) const GESTURE: &str = "c:objc(cs)UIGestureRecognizer(im)initWithTarget:action:";
pub(super) const ATTACH: &str = "c:objc(cs)UIView(im)addGestureRecognizer:";
pub(super) const OBSERVE: &str =
    "c:objc(cs)NSNotificationCenter(im)addObserver:selector:name:object:";
pub(super) const NOTIFICATION_NAME: &str = "s:So18NSNotificationNameayABSScfc";
pub(super) const REMOVE: &str = "c:objc(cs)NSNotificationCenter(im)removeObserver:";
pub(super) const POST: &str = "c:objc(cs)NSNotificationCenter(im)postNotificationName:object:";

pub(super) fn recognized(usr: &str) -> bool {
    matches!(
        usr,
        DELEGATE | BUTTON | GESTURE | ATTACH | OBSERVE | POST | REMOVE
    )
}

#[derive(Deserialize)]
struct Argument {
    label: String,
    text: String,
    selector_byte: Option<u64>,
    literal: Option<String>,
}

#[derive(Deserialize)]
struct Branch {
    kind: EvidenceKind,
    start_byte: u64,
    end_byte: u64,
}

#[derive(Deserialize, Default)]
pub(super) struct Invocation {
    pub block: Option<i64>,
    pub self_property_byte: Option<u64>,
    pub await_byte: Option<u64>,
    #[serde(default)]
    pub closures: Vec<external::ClosureArg>,
    base: Option<String>,
    binding: Option<String>,
    branch: Option<String>,
    #[serde(default)]
    branches: Vec<Branch>,
    arguments: Vec<Argument>,
    #[serde(skip)]
    selector: Option<String>,
}

impl Invocation {
    pub fn conditions(&self, site: &Location, text: &str) -> Result<Vec<Evidence>, Error> {
        let mut conditions = Vec::new();
        for branch in &self.branches {
            let detail = text
                .get(branch.start_byte as usize..branch.end_byte as usize)
                .filter(|s| {
                    !s.trim().is_empty()
                        && branch.end_byte <= site.start_byte
                        && matches!(
                            branch.kind,
                            EvidenceKind::GuardPassed
                                | EvidenceKind::IfTrue
                                | EvidenceKind::IfFalse
                                | EvidenceKind::SwitchCase
                        )
                })
                .ok_or_else(|| Error::Invalid(site.file.clone()))?;
            conditions.push(Evidence {
                kind: branch.kind.clone(),
                detail: detail.into(),
                location: Location {
                    start_byte: branch.start_byte,
                    end_byte: branch.end_byte,
                    ..site.clone()
                },
            });
        }
        // Older CLI streams only supplied a switch label without its range.
        if conditions.is_empty() {
            if let Some(label) = &self.branch {
                conditions.push(Evidence {
                    kind: EvidenceKind::SwitchCase,
                    detail: label.clone(),
                    location: site.clone(),
                });
            }
        }
        Ok(conditions)
    }

    pub fn resolve_selector(&mut self, index: &HashMap<(Role, u64), Option<Symbol>>) {
        self.selector = self
            .arguments
            .iter()
            .filter(|a| matches!(a.label.as_str(), "action" | "selector"))
            .find_map(|a| {
                index
                    .get(&(Role::MethodReference, a.selector_byte?))?
                    .as_ref()
                    .map(|s| s.usr.clone())
            });
    }
    pub(super) fn arg(&self, label: &str) -> Option<&str> {
        self.arguments
            .iter()
            .find(|a| a.label == label)
            .map(|a| a.text.as_str())
    }
}

struct Site {
    source: NodeId,
    location: Location,
    api: String,
    invocation: Invocation,
    conditions: Vec<Evidence>,
}
impl Site {
    fn evidence(&self) -> Vec<Evidence> {
        let mut result = vec![Evidence {
            kind: EvidenceKind::Index,
            detail: self.api.clone(),
            location: self.location.clone(),
        }];
        result.extend_from_slice(&self.conditions);
        result
    }
}
struct Method {
    owner: NodeId,
    id: NodeId,
    usr: String,
    location: Location,
}

#[derive(Default)]
pub(super) struct Events {
    methods: Vec<Method>,
    framework: HashMap<String, String>,
    sites: Vec<Site>,
    names: HashMap<(NodeId, String), (String, Location)>,
}

impl Events {
    pub fn framework_method(&mut self, base: &str, method: &str) {
        if matches!(base, APPEAR | SELECT) {
            self.framework.insert(method.into(), base.into());
        }
    }
    pub fn method(&mut self, owner: &NodeId, id: &NodeId, usr: &str, location: &Location) {
        self.methods.push(Method {
            owner: owner.clone(),
            id: id.clone(),
            usr: usr.into(),
            location: location.clone(),
        });
    }
    pub fn name(&mut self, owner: &NodeId, location: &Location, call: &Invocation) {
        if let (Some(key), Some(value)) = (
            &call.binding,
            call.arguments.first().and_then(|a| a.literal.as_ref()),
        ) {
            self.names.insert(
                (owner.clone(), format!("Self.{key}")),
                (value.clone(), location.clone()),
            );
        }
    }
    pub fn site(
        &mut self,
        source: &NodeId,
        location: &Location,
        api: &Symbol,
        invocation: Invocation,
        conditions: Vec<Evidence>,
    ) {
        self.sites.push(Site {
            source: source.clone(),
            location: location.clone(),
            api: api.usr.clone(),
            invocation,
            conditions,
        });
    }
    fn owner(&self, site: &Site) -> Option<&NodeId> {
        self.methods
            .iter()
            .find(|m| m.id == site.source)
            .map(|m| &m.owner)
    }
    fn registration(&self, site: &Site) -> Option<(&Method, String, Vec<Evidence>)> {
        let call = &site.invocation;
        let owner = self.owner(site)?;
        let mut evidence = site.evidence();
        let handler = if site.api == DELEGATE {
            self.methods.iter().find(|m| {
                m.owner == *owner && self.framework.get(&m.usr).is_some_and(|s| s == SELECT)
            })?
        } else {
            let usr = call.selector.as_ref()?;
            self.methods
                .iter()
                .find(|m| m.owner == *owner && m.usr == *usr)?
        };
        let name = match site.api.as_str() {
            DELEGATE => "UITableViewDelegate.didSelectRowAt".into(),
            BUTTON if call.arg("") == Some("self") && call.arg("for") == Some(".touchUpInside") => {
                "UIControl.touchUpInside".into()
            }
            GESTURE if call.arg("target") == Some("self") => {
                let binding = call.binding.as_deref()?;
                let attach = self.sites.iter().find(|other| {
                    other.api == ATTACH
                        && other.source == site.source
                        && other.invocation.block == call.block
                        && other.location.start_byte >= site.location.end_byte
                        && other.invocation.arg("") == Some(binding)
                })?;
                evidence.extend(attach.evidence());
                "UIGestureRecognizer.action".into()
            }
            OBSERVE
                if call.arg("") == Some("self")
                    && call.arg("object") == Some("self")
                    && call.base.as_deref() == Some("NotificationCenter.default") =>
            {
                let (name, loc) = self.names.get(&(owner.clone(), call.arg("name")?.into()))?;
                evidence.push(Evidence {
                    kind: EvidenceKind::Syntax,
                    detail: format!("name={name}, object=self"),
                    location: loc.clone(),
                });
                for removal in &self.sites {
                    if removal.api == REMOVE
                        && removal.invocation.base == call.base
                        && removal.invocation.arg("") == Some("self")
                        && self.owner(removal) == Some(owner)
                    {
                        evidence.extend(removal.evidence());
                    }
                }
                format!("NotificationCenter.{name}")
            }
            _ => return None,
        };
        evidence.push(Evidence {
            kind: EvidenceKind::ReceiverBinding,
            detail: format!("self → {}", handler.usr),
            location: site.location.clone(),
        });
        Some((handler, name, evidence))
    }

    pub fn emit(&self, builder: &mut Builder, module: &str) {
        let mut posts = Vec::new();
        for site in &self.sites {
            if site.api == POST {
                let operation = external(builder, module, site, "NotificationCenter.post");
                posts.push((site, operation));
            }
        }
        for method in &self.methods {
            if self.framework.get(&method.usr).is_some_and(|s| s == APPEAR) {
                delivery(
                    builder,
                    module,
                    "UIViewController.viewDidAppear".into(),
                    method,
                    &method.location,
                    vec![Evidence {
                        kind: EvidenceKind::Index,
                        detail: format!("{} overrides {APPEAR}", method.usr),
                        location: method.location.clone(),
                    }],
                );
            }
        }
        for site in &self.sites {
            if site.api == POST {
                continue;
            }
            let Some((handler, name, evidence)) = self.registration(site) else {
                if site.api != DELEGATE {
                    let name = match site.api.as_str() {
                        REMOVE => "NotificationCenter.removeObserver",
                        ATTACH => "UIView.addGestureRecognizer",
                        _ => &site.api,
                    };
                    external(builder, module, site, name);
                }
                continue;
            };
            edge(
                builder,
                &site.source,
                &handler.id,
                TransitionKind::RegisterCallback,
                &site.location,
                evidence.clone(),
            );
            let event = delivery(builder, module, name, handler, &site.location, evidence);
            if site.api == OBSERVE {
                for (post, operation) in &posts {
                    if self.owner(post) == Some(&handler.owner)
                        && matches_notification(&site.invocation, &post.invocation)
                    {
                        let mut evidence = post.evidence();
                        evidence.extend(site.evidence());
                        edge(
                            builder,
                            operation,
                            &event,
                            TransitionKind::PublishEvent,
                            &post.location,
                            evidence,
                        );
                    }
                }
            }
        }
    }
}

fn matches_notification(observer: &Invocation, post: &Invocation) -> bool {
    observer.base == post.base
        && observer.arg("name") == post.arg("name")
        && observer.arg("object") == post.arg("object")
}

fn external(builder: &mut Builder, module: &str, site: &Site, name: &str) -> NodeId {
    let loc = &site.location;
    // Keep distinct post sites separate so one sender cannot inherit another's subscriptions.
    let id = builder.node(
        module,
        format!("external:{}:{}", loc.file, loc.start_byte),
        name.into(),
        NodeKind::ExternalOperation,
        None,
        super::external::event_description(&site.api),
    );
    edge(
        builder,
        &site.source,
        &id,
        TransitionKind::Call,
        loc,
        site.evidence(),
    );
    id
}

fn delivery(
    builder: &mut Builder,
    module: &str,
    name: String,
    handler: &Method,
    site: &Location,
    mut evidence: Vec<Evidence>,
) -> NodeId {
    let id = builder.node(
        module,
        format!("event:{}:{}", site.file, site.start_byte),
        name.clone(),
        NodeKind::Event,
        None,
        None,
    );
    evidence.push(Evidence {
        kind: EvidenceKind::ApiContract,
        detail: format!("{name} → {}", handler.usr),
        location: handler.location.clone(),
    });
    edge(
        builder,
        &id,
        &handler.id,
        TransitionKind::EventDelivery,
        &handler.location,
        evidence,
    );
    id
}

fn edge(
    builder: &mut Builder,
    source: &NodeId,
    target: &NodeId,
    kind: TransitionKind,
    location: &Location,
    evidence: Vec<Evidence>,
) {
    let certainty = if matches!(
        kind,
        TransitionKind::EventDelivery | TransitionKind::PublishEvent
    ) {
        Certainty::Possible
    } else {
        Certainty::Established
    };
    builder.records.push(Record::Execution {
        source: source.clone(),
        target: Target::Resolved {
            node: target.clone(),
        },
        kind,
        location: location.clone(),
        evidence,
        certainty,
        external_implementation: true,
    });
}

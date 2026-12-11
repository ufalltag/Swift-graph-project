//
//  external.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::*;

const UI: &str = "System/Library/Frameworks/UIKit.framework/Headers/UIView.h";
const CENTER: &str = "System/Library/Frameworks/Foundation.framework/Headers/NSNotification.h";
const CONCURRENCY: &str =
    "usr/lib/swift/_Concurrency.swiftmodule/arm64-apple-ios-simulator.swiftinterface";

fn description(summary: &str, path: &str, line: u32) -> ApiDescription {
    ApiDescription {
        summary: summary.into(),
        sdk: "iPhoneSimulator27.2".into(),
        path: path.into(),
        line,
    }
}

pub(super) fn event_description(usr: &str) -> Option<ApiDescription> {
    Some(match usr {
        events::POST => description(
            "Публикует уведомление с именем и объектом отправителя.",
            CENTER,
            143,
        ),
        events::REMOVE => description("Снимает регистрацию наблюдателя.", CENTER, 158),
        events::OBSERVE => description(
            "Регистрирует наблюдателя и селектор с фильтрами имени и объекта.",
            CENTER,
            130,
        ),
        events::ATTACH => description("Подключает распознаватель жеста к представлению.", UI, 406),
        events::BUTTON => description(
            "Связывает действие и получателя с событиями контрола.",
            "System/Library/Frameworks/UIKit.framework/Headers/UIControl.h",
            103,
        ),
        events::GESTURE => description(
            "Создаёт распознаватель с получателем и действием.",
            "System/Library/Frameworks/UIKit.framework/Headers/UIGestureRecognizer.h",
            40,
        ),
        _ => return None,
    })
}

const ANIMATE: &str = "c:objc(cs)UIView(cm)animateWithDuration:animations:completion:";
const TASK: &str =
    "s:ScT12_Concurrencys5NeverORs_rlE4name8priority9operationScTyxACGSSSg_ScPSgxyYaYAcntcfc";
const YIELD: &str = "s:ScT12_Concurrencys5NeverORszACRs_rlE5yieldyyYaFZ";

pub(super) struct Contract {
    usr: &'static str,
    name: &'static str,
    api: ApiDescription,
}

pub(super) fn contract(usr: &str) -> Option<Contract> {
    let (usr, name, api) = match usr {
        ANIMATE => (
            ANIMATE,
            "UIView.animate(withDuration:animations:completion:)",
            description(
                "Принимает длительность, блок animations и необязательный completion. Значение finished передаёт UIKit.",
                UI, 372,
            ),
        ),
        TASK => (
            TASK,
            "Task.init(name:priority:operation:)",
            description(
                "Создаёт задачу с асинхронной операцией operation и необязательными именем и приоритетом.",
                CONCURRENCY, 3766,
            ),
        ),
        YIELD => (
            YIELD,
            "Task.yield()",
            description(
                "Асинхронная точка уступки выполнения без возвращаемого значения. Смена потока не гарантирована.",
                CONCURRENCY, 2935,
            ),
        ),
        _ => return None,
    };
    Some(Contract { usr, name, api })
}

#[derive(Deserialize)]
pub(super) struct ClosureArg {
    label: String,
    start_byte: u64,
}

struct Pending {
    caller: NodeId,
    operation: NodeId,
    parameter: &'static str,
    contract: Evidence,
}

#[derive(Default)]
pub(super) struct Boundaries<'a> {
    module: &'a str,
    awaits: HashMap<(NodeId, i64), Location>,
    pending: HashMap<u64, Pending>,
}

impl<'a> Boundaries<'a> {
    pub fn new(module: &'a str) -> Self {
        Self {
            module,
            ..Self::default()
        }
    }
    pub fn context(
        &mut self,
        source: &NodeId,
        loc: &Location,
        call: &events::Invocation,
        text: &str,
    ) -> Result<Vec<Evidence>, Error> {
        let mut evidence = Vec::new();
        if let Some(branch) = &call.branch {
            evidence.push(Evidence {
                kind: EvidenceKind::Syntax,
                detail: branch.clone(),
                location: loc.clone(),
            });
        }
        let block = call.block.map(|b| (source.clone(), b));
        if let Some(previous) = block
            .as_ref()
            .and_then(|key| self.awaits.get(key))
            .filter(|last| last.end_byte <= loc.start_byte)
        {
            evidence.push(Evidence {
                kind: EvidenceKind::AfterAwait,
                detail: "Продолжение вызывающего кода после await".into(),
                location: previous.clone(),
            });
        }
        if let Some(start) = call.await_byte {
            if !text
                .get(start as usize..loc.start_byte as usize)
                .is_some_and(|s| s.starts_with("await"))
            {
                return Err(Error::Invalid(loc.file.clone()));
            }
            let awaited = Location {
                start_byte: start,
                ..loc.clone()
            };
            evidence.push(Evidence {
                kind: EvidenceKind::Await,
                detail: "await".into(),
                location: awaited.clone(),
            });
            if let Some(key) = block {
                self.awaits.insert(key, awaited);
            }
        }
        Ok(evidence)
    }

    pub fn register(
        &mut self,
        builder: &mut Builder,
        source: &NodeId,
        loc: &Location,
        api: Contract,
        call: events::Invocation,
        mut evidence: Vec<Evidence>,
    ) {
        let basis = Evidence {
            kind: EvidenceKind::ApiContract,
            detail: format!(
                "{} — {} {}:{}",
                api.name, api.api.sdk, api.api.path, api.api.line
            ),
            location: loc.clone(),
        };
        let operation = builder.node(
            self.module,
            format!("external:{}:{}", loc.file, loc.start_byte),
            api.name.into(),
            NodeKind::ExternalOperation,
            None,
            Some(api.api),
        );
        evidence.push(Evidence {
            kind: EvidenceKind::Index,
            detail: api.usr.into(),
            location: loc.clone(),
        });
        evidence.push(basis.clone());
        builder.records.push(Record::Execution {
            source: source.clone(),
            target: Target::Resolved {
                node: operation.clone(),
            },
            kind: TransitionKind::Call,
            location: loc.clone(),
            evidence,
            certainty: Certainty::Established,
            external_implementation: true,
        });
        let explicit_animations = call.arg("animations").is_some();
        for arg in call.closures {
            let parameter = match (api.usr, arg.label.as_str()) {
                (TASK, "operation" | "") => "operation",
                (ANIMATE, "animations") => "animations",
                (ANIMATE, "completion") => "completion",
                (ANIMATE, "") if explicit_animations => "completion",
                (ANIMATE, "") => "animations",
                _ => continue,
            };
            if (loc.start_byte..loc.end_byte).contains(&arg.start_byte) {
                self.pending.insert(
                    arg.start_byte,
                    Pending {
                        caller: source.clone(),
                        operation: operation.clone(),
                        parameter,
                        contract: basis.clone(),
                    },
                );
            }
        }
    }

    pub fn closure(&mut self, builder: &mut Builder, parent: &NodeId, id: &NodeId, loc: &Location) {
        let Some(pending) = self
            .pending
            .remove(&loc.start_byte)
            .filter(|p| p.caller == *parent)
        else {
            return;
        };
        let binding = Evidence {
            kind: EvidenceKind::CallbackArgument,
            detail: format!("Аргумент {}", pending.parameter),
            location: loc.clone(),
        };
        let execution = if pending.parameter == "operation" {
            TransitionKind::AsyncStart
        } else {
            TransitionKind::InvokeCallback
        };
        for (source, kind, certainty) in [
            (
                pending.caller,
                TransitionKind::RegisterCallback,
                Certainty::Established,
            ),
            (pending.operation, execution, Certainty::Possible),
        ] {
            builder.records.push(Record::Execution {
                source,
                target: Target::Resolved { node: id.clone() },
                kind,
                location: loc.clone(),
                evidence: vec![pending.contract.clone(), binding.clone()],
                certainty,
                external_implementation: true,
            });
        }
    }
}

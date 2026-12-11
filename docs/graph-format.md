<!--
  graph-format.md
  Swift Graph

  Created by Fayrushin Tagir on 2026-12-11.
-->

# Формат графа v1

Исполняемое определение: `app/src-tauri/src/graph.rs`. Пример: `fixtures/graph/example.jsonl` (синтетический, не результат анализа Swift). Чтение: `swift_graph::graph::read_json_lines(reader)`.

UTF-8, один объект на строку, LF или CRLF; последняя строка может не иметь перевода строки. Пустые строки, пустой поток, неизвестная версия, неизвестные поля и виды записей — ошибка с номером строки. Обёртка содержит обязательные `version: 1` и `payload`. Ошибка не возвращает частичный Graph.

| record | Обязательные поля payload |
|---|---|
| node | id, module, identity, name, kind |
| structural | source, target, kind |
| execution | source, target, kind, location, evidence, certainty, external_implementation |

NodeId — строка; ссылки source/target указывают на существующие узлы, включая объявленные ниже. id и пара (module, identity) уникальны. Имена могут совпадать, например у перегрузок. Правила идентичности и совместного использования узлов сценариями заданы в ADR 0002.

Виды узлов: module, folder, file, type, protocol, extension, method, closure, event, external_operation. Структура: contains, declares, depends_on, inherits, extends, conforms_to, overrides. Исполнение: call, register_callback, invoke_callback, async_start, publish_event, event_delivery. Регистрация callback не означает его вызов.

Цель исполнения:

- `{"kind":"resolved","node":"node-id"}` — ссылка на узел; certainty established или possible.
- `{"kind":"unresolved","reference":"receiver.open()","reason":"index unavailable"}` — исходное выражение и причина; certainty только unresolved.

`external_implementation` — обязательный boolean, независимый от certainty. Он означает, что реализация находится за границей анализируемого собственного кода; false не доказывает разрешённость. Для нескольких кандидатов сохраняется отдельный possible-переход к каждому кандидату с общим местом вызова.

`location`: file — путь относительно корня проекта, revision — непрозрачный идентификатор точного содержимого файла, start_byte/end_byte — полуоткрытый диапазон UTF-8 байтов, с нуля, start < end. Это не координаты текущего файла после редактирования. Проверка соответствия ревизии и содержимого относится к хранению снимка в 2.4.

`evidence` — непустой массив объектов {kind, detail, location}. kind: syntax, index, receiver_binding, protocol_conformance, api_contract, callback_argument, await, after_await. detail содержит проверяемое объяснение (например USR результата запроса или основание привязки получателя), location — место доказательства. Валидатор проверяет структуру и наличие полей, но не истинность вывода анализатора. Возможный протокольный кандидат не становится established только из-за наличия соответствия протоколу.

Снимок хранит узлы один раз, ссылки на них не создают копий. API Graph предоставляет только чтение после валидации.

Узел может содержать поле declaration формата location. Построитель прямых вызовов записывает в него полный диапазон объявления или замыкания. Ребро declares идёт от файла или лексического владельца к объявлению, extends от расширения к расширяемому типу. У call поле location охватывает выражение вызова. Store::call_source возвращает его текст, Store::call_line возвращает номер первой строки с единицы и её текст после проверки ревизии. См. [ADR 0008](adr/0008-direct-calls.md).

Для внешних событий register_callback связывает регистрирующий метод с обработчиком. Вход event_delivery идёт от узла event к обработчику и имеет certainty possible. Для NotificationCenter установленный call ведёт к external_operation конкретного post, затем publish_event ведёт к подходящему event с certainty possible. Доставка может быть синхронной. Для этих связей external_implementation отражает участие фреймворка. [ADR 0010](adr/0010-event-sources.md) описывает основания и ограничения.

Узел external_operation может содержать объект api. Его поля summary (описание по сигнатуре), sdk (имя и версия SDK), path (путь относительно корня этого SDK) и line (строка с единицы) обязательны при наличии объекта. Для перехода к основанию нужно открыть path в указанной версии SDK. Старые снимки без api читаются как прежде.

Для inline-замыкания callback_argument указывает имя параметра и диапазон замыкания. Ребро register_callback от вызывающего кода фиксирует передачу. Ребро invoke_callback или async_start от внешней операции помечается possible и external_implementation=true. Доказательство await указывает диапазон выражения с ключевым словом, after_await ссылается на предыдущую границу в том же блоке. Источником вызова после await остаётся владелец блока. [ADR 0011](adr/0011-async-boundaries.md).

## Сценарии и управление

Для Swift `for` узел `loop_header` охватывает заголовок до открывающей скобки, `loop_body` — тело вместе со скобками. Ребро `loop_enter` ведёт от владельца к заголовку, `loop_iteration` от заголовка к телу при наличии элемента, `loop_back` от тела к заголовку с местом на закрывающей скобке. Установленная связь означает синтаксическое правило перехода. Тело может исполниться ноль раз. Вызовы внутри и после цикла по-прежнему исходят от владельца. См. [ADR 0012](adr/0012-scenario-traversal.md).

`swift_graph::scenario::Traversal::new(&graph)` индексирует снимок. Метод `events()` возвращает сценарии всех узлов event, `from_node(&id)` строит сценарий от заданного узла или возвращает None для неизвестного id. Сценарий содержит исходный entry, уникальные ссылки на NodeId в nodes и ссылки на исходные рёбра исполнения в edges. Неразрешённая цель завершает только свой переход. Регистрации доступны в registrations, переход к обработчику происходит по ребру запуска или доставки. Порядок обхода не задаёт приоритет пути.

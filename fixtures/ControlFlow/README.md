<!-- README.md | Автор: ufalltag | Создан: 2026-12-10 -->

# ControlFlow — эталонные Swift-примеры (1.3)

Маленький UIKit-проект без сторонних пакетов и сети. Открыть
`ControlFlow.xcodeproj`, выбрать общую схему `ControlFlow` и iPhone Simulator.
Минимальная ОС — iOS 17.0, Swift language mode 5, strict concurrency complete.
Проверенная среда и фактический результат — [отчёт 1.3](../../reports/tasks/1.3.md).

Основной таргет `ControlFlow` содержит только `Sources/`. Таргеты
`ControlFlowTests` и `ControlFlowUITests` проверяют поведение; при анализе
сценария приложения не добавлять их точки входа к основному таргету.
Вызовы с константами из unit-тестов не сужают runtime-выбор из UI.

## Сборка и проверка

Из корня репозитория Swift Graph:

```sh
xcodebuild -project fixtures/ControlFlow/ControlFlow.xcodeproj \
  -scheme ControlFlow -configuration Debug \
  -destination 'generic/platform=iOS Simulator' \
  -derivedDataPath DerivedData/control-flow \
  CODE_SIGNING_ALLOWED=NO COMPILER_INDEX_STORE_ENABLE=YES build

xcrun simctl list devices available
xcodebuild -project fixtures/ControlFlow/ControlFlow.xcodeproj \
  -scheme ControlFlow -configuration Debug \
  -destination 'platform=iOS Simulator,name=iPhone 18 Pro,OS=27.2' \
  -derivedDataPath DerivedData/control-flow \
  -resultBundlePath DerivedData/control-flow-tests-new.xcresult \
  -parallel-testing-enabled NO CODE_SIGNING_ALLOWED=NO test
```

Для другой среды заменить destination доступным симулятором. Для повторного
прогона указать новый путь `.xcresult`: Xcode не перезаписывает существующий.
Индекс приложения: `DerivedData/control-flow/Index.noindex/DataStore`.
Схема включает unit- и UI-тесты. Сборка сама по себе не доказывает правильность
будущего анализатора; таблицы ниже — ожидаемый результат для задач 4–5.

## Воспроизведение через окно

Верхняя строка показывает след последнего примера. На запуске — `appeared`.
Переключатель **Remote / enabled** — вход, который нельзя узнать статически.

| Действие | Видимый результат |
|---|---|
| Fixed protocol при любом положении переключателя | `local` |
| Dynamic protocol: выключен / включён | `local` / `remote` |
| External completion | `completion:finished` (при прерывании возможен `completion:interrupted`) |
| Async / await | `before-await, after-await` |
| Branch: выключен / включён | `rejected, finished` / `accepted, finished` |
| Loop | `visit:1, visit:2, visit:3, finished` |
| Override | `detail` |
| Notification | `notification` |
| Selection | `selected` |
| Tap here for gesture | `gesture` |

UI-тест проходит эту последовательность настоящими нажатиями и проверяет
текст. Unit-тесты отдельно проверяют пустой цикл и повторяющиеся значения.
Для completion при Reduce Motion длительность равна нулю; внешний вызов и
продолжение сохраняются. Наблюдаемый след подтверждает выбранные тестовые
пути, но не превращает все статические альтернативы в установленные рёбра.

## Правила чтения эталона

Ниже `S` = [Sources/Scenarios.swift](Sources/Scenarios.swift),
`V` = [Sources/ExamplesViewController.swift](Sources/ExamplesViewController.swift).
Места указаны как `файл:строка`; комментарии `edge: ...` — устойчивые якоря
для поиска при сдвиге строк. Полные объявления находятся в тех же файлах.
Разметка относится к исходникам в одном коммите с этим README.

- **Установленная цель** — привязка получателя/прямой вызов доказаны кодом.
  Условие ветви всё равно сохраняется, оно не является неоднозначной целью.
- **Возможная цель** — runtime-выбор или callback внешнего API. Внешность
  указывается отдельно от определённости. UIKit, Foundation и Swift runtime
  остаются внешними узлами, даже если доступен SDK.
- **Регистрация** передаёт обработчик, но не означает, что он уже исполнен.
  Структурные conforms/override не являются рёбрами вызова.
- `Trace.record`, `Trace.clear` и `didChange` — общий диагностический хвост.
  Они не заменяют связи между функциями примера. Из `record`/`clear` возможен
  callback на V:29–32 по присваиванию V:29; guard weak self может остановить его.
  Эти вспомогательные рёбра допустимы, но не входят в оцениваемый набор ниже.

## P1. Фиксированный получатель через протокол

Вход: `ProtocolExamples.fixed(trace:)` (S:37). Обе реализации объявлены
в одном файле: `LocalOpener.open(trace:)` S:28, `RemoteOpener.open(trace:)` S:32;
требование `ArticleOpening.open(trace:)` — S:24.

| ID | Ожидаемое ребро | Основание |
|---|---|---|
| P1.1 | fixed → LocalOpener.open, **установлено**, внутреннее | S:39 `fixed-call`; локальный `let opener: any ArticleOpening = LocalOpener()` S:38 |

Ошибки: fixed → RemoteOpener.open; две равноправные реализации только потому,
что обе соответствуют протоколу; завершение на абстрактном требовании без
привязки к LocalOpener; ребро вызова из LocalOpener в RemoteOpener.

## P2. Динамический получатель через тот же протокол

Вход: `ProtocolExamples.dynamic(useRemote:trace:)` S:42; UI передаёт
`choice.isOn` на V:122 (`runtime-input`). Значение может меняться между тапами.

| ID | Ожидаемое ребро | Основание |
|---|---|---|
| P2.1 | dynamic → RemoteOpener.open, **возможно**, внутреннее | S:49 `dynamic-call`, присваивание S:45 при useRemote == true |
| P2.2 | dynamic → LocalOpener.open, **возможно**, внутреннее | То же место S:49, присваивание S:47 при useRemote == false |

Обе цели относятся к **одному** месту вызова. Ошибки: одна безусловная цель
по начальному положению UISwitch или константе из теста; обе реализации
исполняются последовательно за один вызов; любая возможная цель помечена
установленной без ограничения контекста. Это отрицательный эталон завышенной
определённости для 5.4. При анализе отдельно специализируемого вызова с известным
аргументом сужение допустимо, но не заменяет результат UI-сценария.

## O. Переопределение

Вход: `FlowExamples.overridden(trace:)` S:64. Базовый метод
`BasePresenter.present(trace:)` S:55; override — `DetailPresenter.present(trace:)` S:59.

| ID | Ожидаемое ребро | Основание |
|---|---|---|
| O.1 | overridden → DetailPresenter.present, установлено, внутреннее | S:66 `override-call`; получатель базового типа привязан к DetailPresenter на S:65 |

Ошибки: вызов только BasePresenter.present по объявленному типу; выполнение
base после override без `super.present`; трактовка отношения наследования
как второго вызова. Unit-тест подтверждает `detail` без `base`.

## C. Внешний completion

Вход: `CompletionExample.run(view:trace:duration:)` S:101.

| ID | Ожидаемое ребро | Основание |
|---|---|---|
| C.1 | run → UIKit `UIView.animate(withDuration:animations:completion:)`, установленный внешний вызов | S:102 `external-animation` |
| C.2 | run передаёт animations-замыкание S:102–104 во внешний API, регистрация | Параметр `animations`; тело меняет alpha, не вызывает completed |
| C.3 | run передаёт completion-замыкание S:104–106 во внешний API, регистрация | `external-completion`, параметр `(Bool) -> Void` |
| C.4 | UIKit → animations-замыкание S:102–104, возможное внешнее исполнение | По назначению параметра; не превращать передачу closure в прямой вызов тела из run |
| C.5 | UIKit → completion-замыкание S:104–106, возможный внешний callback | Сигнатура completion, значение finished задаёт UIKit |
| C.6 | completion-замыкание → `CompletionExample.completed(finished:trace:)` S:109, установленная внутренняя цель при исполнении callback | S:105 `completion-call` |

Основание внешнего API: установленный iPhoneSimulator 27.2 SDK,
`System/Library/Frameworks/UIKit.framework/Headers/UIView.h:372`:
`animateWithDuration:animations:completion:` принимает nonescaping animations
и nullable completion с аргументом `BOOL finished`. Найти на другом SDK:

```sh
sdk_path="$(xcrun --sdk iphonesimulator --show-sdk-path)"
rg -n 'animateWithDuration:.*animations:.*completion:' "$sdk_path/System/Library/Frameworks/UIKit.framework/Headers/UIView.h"
```

Это объяснение по сигнатуре SDK, не анализ реализации UIKit. Ошибки: остановиться
на animate и потерять C.5–C.6; прямое run → completed; animations → completed;
объявить completion гарантированным синхронным шагом; всегда считать finished
равным true; раскрыть выдуманный внутренний граф UIKit. Длительность 0 в тесте
не является доказательством общего порядка callback для любой анимации.

## A. Async/await

Вход: ветка Async / await в `tableView(_:didSelectRowAt:)` V:127–131;
`FlowExamples.asynchronous(trace:)` S:90.

| ID | Ожидаемое ребро | Основание |
|---|---|---|
| A.1 | didSelectRowAt → внешняя Task.init, регистрация operation V:129–131 | V:129 `task-register` |
| A.2 | Swift concurrency runtime → operation V:129–131, возможный внешний запуск | Не прямой вызов closure при создании Task |
| A.3 | operation → FlowExamples.asynchronous, установленная внутренняя цель с await | V:130 `task-call`, конкретный flow |
| A.4 | asynchronous → внешняя `Task.yield()`, установленный вызов | S:92 `await-yield` |
| A.5 | продолжение asynchronous после await → `resumed(trace:)` S:96, установленная внутренняя цель | S:93 `await-resume`; сохраняется граница await |

Ошибки: оборвать цепь на Task.init или yield; resumed до await; назвать yield
источником прямого вызова resumed; утверждать, что yield обязательно переключит
поток; считать cancel автоматическим прекращением тела (пример не проверяет
флаг отмены, yield не бросает ошибку). Unit-тест проверяет порядок двух записей.

## B. Ветвление и общий хвост

Вход: `FlowExamples.branch(enabled:trace:)` S:69, UI передаёт choice.isOn (V:133).

| ID | Ожидаемое ребро | Основание |
|---|---|---|
| B.1 | branch → accepted S:85, установленная цель, условие enabled | S:71 `branch-true` |
| B.2 | branch → rejected S:86, установленная цель, условие !enabled | S:73 `branch-false` |
| B.3 | branch → finished S:88, общий хвост после обеих ветвей | S:75 `branch-join` |

Ошибки: accepted → rejected; обе ветви обязательны в одном проходе;
отдельные копии символа finished для каждой ветви; accepted/rejected → finished
как прямой вызов внутри этих методов. Общий хвост исполняет branch после возврата.

## L. Цикл

Вход: `FlowExamples.loop(values:trace:)` S:78. Массив — параметр; пример в UI
передаёт [1, 2, 3], тесты также передают [] и [3, 3, 7].

| ID | Ожидаемое ребро/переход | Основание |
|---|---|---|
| L.1 | loop → visit(_:trace:) S:87, установленная цель, 0…N исполнений | S:80 `loop-body`, заголовок S:79 `loop-header` |
| L.2 | конец тела → заголовок for, обратный переход управления | S:81 `loop-back` → S:79; следующая итерация при наличии элемента |
| L.3 | выход из for → finished(trace:) S:88, установленный вызов из loop | S:82 `loop-exit`, в том числе при пустом массиве |

L.2 — требование к представлению управления/обходу, **не рекурсивный вызов**
visit → visit и не loop → loop. Конкретный формат узлов управления предстоит
определить в 2.2; здесь фиксируется семантика, а не новый контракт хранения.
Ошибки: развернуть три копии символа visit по UI-массиву; выполнить тело хотя бы
раз для []; потерять обратный переход; зациклить обход навсегда; пропустить finished.

## E. Источники событий

Все символы этого раздела — в ExamplesViewController. Источник входа находится
во фреймворке, а объявление обработчика — в V. После входа обычные вызовы внутри
обработчика имеют установленные цели; вход не становится гарантированным.

| ID | Ожидаемый вход и продолжение | Регистрация / основание | Ошибочные рёбра |
|---|---|---|---|
| E.1 | UIKit lifecycle → viewDidAppear(_:) V:82 → Trace.record V:84 | override, `lifecycle-entry`; возможный внешний вход | Прямой viewDidLoad → viewDidAppear; отношение override как вызов без события |
| E.2 | UIKit touchUpInside → fixedTapped V:92 → ProtocolExamples.fixed V:94 | addTarget V:46 `button-register`, `button-entry` | addTarget → немедленный fixedTapped; нажатие → RemoteOpener в обход fixed |
| E.3 | UIKit recognizer → gestureTapped V:97 → Trace.record V:99 | target/action V:56, addGestureRecognizer V:57; `gesture-register`, `gesture-entry` | Регистрация → немедленный gestureTapped; Button touchUpInside вместо gesture |
| E.4 | UITableView → tableView(_:didSelectRowAt:) V:117 → selectedItem V:141 (строка Selection) | delegate = self V:62, `delegate-register`, `selection-entry` | Присваивание delegate → немедленный didSelect; вызов cellForRowAt как обработчик выбора; все case switch за один выбор |
| E.5 | NotificationCenter → didRefresh(_:) V:102 → Trace.record V:103 | addObserver V:78–79, selector, name ControlFlow.refreshed и object self; post V:139 | addObserver → немедленный didRefresh; любой post с другим name/object → этот обработчик; потерять обработчик на внешней границе |

E.4 одновременно проверяет выбор элемента и callback делегата, в отличие от
target/action кнопки. UITableViewDataSource (V:106,108) отвечает за данные,
его методы не следует выдавать за результат выбора элемента.

Для E.5 отдельно сохранить установленный **внешний вызов post** на V:139,
привязку observer и **возможную доставку через Foundation**. Доставка selector
может происходить синхронно внутри post; её нельзя всегда называть async Task.
Имя и object ограничивают выбор обработчика. Регистрация удаляется в deinit:89.
Якоря: `notification-register`, `notification-post`, `notification-entry`.

## Как сравнивать с будущим анализатором

1. Анализировать app target в той же версии fixture, без тестовых точек входа.
2. Для каждого ID выше записать фактические источник, цель, место вызова,
   условие, основание, определённость и внешность. Для регистраций отдельно
   проверять привязку closure/selector и переход к последующему исполнению.
3. Перечислить пропуски и ложные цели из разделов «Ошибки», отдельно отметить
   P2.1/P2.2, если возможная цель ошибочно стала установленной.
4. Проверить ветвления, общий хвост и конечность обхода цикла. Структурные
   conforms/inherits и диагностические вызовы не смешивать с этим набором.

Текущая задача не заявляет автоматическое восстановление этих рёбер: анализатор
будет реализован позднее. Тесты подтверждают поведение примеров, а таблицы
фиксируют независимый ручной эталон до разработки правил анализа.

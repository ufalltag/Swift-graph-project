<!-- search-open-article.md | Автор: ufalltag | Создан: 2026-12-10 -->

# Wikipedia: открыть статью из результата поиска

Эталон задачи 1.2, дата проверки 2026-12-10. SHA:
`dfec36ca8bb4656dffb16ec4ab781987478d087a`.
Вход и доказательство сборки/индекса — [отчёт 1.1](../../reports/tasks/1.1.md).
Все ссылки ниже закреплены на этом SHA; номера строк не относятся к ветке main.

## Условия и конечная точка

Сценарий **S1**: на экране поиска показан стандартный список лексических
результатов; пользователь нажимает строку обычной статьи Wikipedia.
Например, URL `https://en.wikipedia.org/wiki/Swift_(programming_language)`.
Это условный статический путь, а не результат запуска приложения.

Условия основного пути: строка ещё существует в модели; контроллеры из weak
захватов живы; доступны dataStore и navigationController; custom
`SearchViewController.articleTappedAction` отсутствует; результат не semantic;
URL распознан как статья основного пространства, не Main Page и не thankyou;
создание ArticleViewController успешно. `needsNewTab = false`,
`tabConfig = .appendArticleAndAssignCurrentTab`.

Конечная точка открытия экрана — передача нового ArticleViewController в
`UINavigationController.pushViewController(_:animated:)`. Дополнительно
размечено продолжение жизненного цикла до `WKWebView.load(_:)`: приложение
передало запрос HTML движку WebKit. Это **не доказательство** успешной загрузки
сети, исполнения JavaScript или появления текста на экране. Внутренности
загрузки ресурсов, аналитика, сохранение истории, оформление toolbar и
последующие действия пользователя не входят в выбранный маршрут.
Их реальные вызовы не следует объявлять ложными рёбрами всего графа.

## Привязка объектов и обработчиков до события

Это основания разрешения целей, а не последовательность исполнения после tap.

- `SearchViewController.searchResultsVC` создаёт конкретный
  `SearchResultsViewController` и присваивает ему callback
  `articleTappedAction`: [SearchViewController.swift:129–169][search-binding].
- `SearchResultsViewController.resultsViewModel` создаётся через
  `makeResultsViewModel()`; та передаёт `tapAction`:
  [SearchResultsViewController.swift:560–565][hosting],
  [SearchResultsViewController+ResultsList.swift:26–54][make-model].
  `WMFSearchResultsViewModel.init(...)` сохраняет callback в private let:
  [WMFSearchResultsViewModel.swift:158–189][model-init].
- Тот же resultsViewModel передан в `WMFSearchResultsView` внутри
  `UIHostingController` ([560–565][hosting]); контейнер UIKit показывает
  hosting controller через `showSearchResults(animated:)` и
  `embedInContainer(_:animated:)` ([196–235][embed]).
  Это граница **UIKit → SwiftUI**, оба прикладных модуля собственные.
- `WMFSearchResultsView.resultsList` передаёт ту же модель и result в
  `WMFSearchResultRow` для `.standard`:
  [WMFSearchResultsView.swift:58–82][list].
  `WMFSearchResultRow.body` регистрирует action у SwiftUI Button:
  [WMFSearchResultRow.swift:29–43][row].
  Создание Button не исполняет action.

## Рёбра маршрута

ID рёбер предназначены для построчного сравнения в 5.3. Замыкание идентифицируется
владельцем, назначением и диапазоном строк. «Установлен» означает подтверждённую
цель при выполнении условий строки, а не неизбежность исполнения. Внешность
указана отдельно. Возврат из вызова не подменяется новым ребром вызова.

| ID | Источник → цель (символы и места) | Место перехода, основание и условие |
|---|---|---|
| E01 | SwiftUI Button → action в `WMFSearchResultRow.body` [30–32][row] | Регистрация на строке 30; **возможный внешний вход** по нажатию. Реализация диспетчеризации SwiftUI вне проекта. |
| E02 | action Button [30–32][row] → `WMFSearchResultsViewModel.tap(_:)` [438–442][tap] | Строка 31, прямой вызов конкретной модели; установлен, внутренний, модуль WMFComponents. |
| E03 | `WMFSearchResultsViewModel.tap(_:)` [438–442][tap] → замыкание `tapAction` в `SearchResultsViewController.makeResultsViewModel()` [44–54][make-model] | Строка 441, callback. Привязка через init:189 и makeResultsViewModel:44. Установлен для этой модели, если index найден (guard:439). Переход WMFComponents → Wikipedia, оба собственные. |
| E04 | замыкание `tapAction` [44–54][make-model] → `SearchResultsViewController.openArticle(for:needsNewTab:)` [100–108][open] | Строка 53, прямой вызов после guard self:45, передаёт false. Установлен, внутренний. До него выполняются логирование (условно) и saveLastSearch:52. |
| E05 | `openArticle(for:needsNewTab:)` [100–108][open] → замыкание `vc.articleTappedAction` в `SearchViewController.searchResultsVC` [149–169][search-binding] | Строка 106, optional callback в else. Присваивание:149 связывает именно этот results VC с замыканием. Установлен при указанной привязке и отсутствии semantic-ветки; при nil перехода нет. |
| E06 | замыкание `vc.articleTappedAction` [149–169][search-binding] → `LinkCoordinator.start()` [42–62][link-start] | Строка 164. Конкретный LinkCoordinator создан на 156–163; guard:150 и customAction == nil:152. Установлен, внутренний; USR подтверждён индексом в 1.1. |
| E07 | `LinkCoordinator.start()` [42–62][link-start] → `ArticleCoordinator.start()` [209–264][article-start] | Строка 58, конкретный ArticleCoordinator создан на 48–56. Только case .article после `destination(for:)`. Установлен, внутренний, условная ветвь. |
| E08 | `ArticleCoordinator.start()` [209–264][article-start] → `ArticleViewController.init?(articleURL:dataStore:theme:source:schemeHandler:previousPageViewObjectID:)` [230–251][article-init] | Строка 220, прямой failable init. URL есть (guard:211), schemeHandler использует default nil. Установлен, внутренний. При nil start возвращает false. |
| E09 | `ArticleViewController.init?` [230–251][article-init] → `-[MWKDataStore fetchOrCreateArticleWithURL:]` [1028–1031][objc-fetch] | Строка 232: Swift `fetchOrCreateArticle(with:)` импортирует selector из [MWKDataStore.h:99–103][objc-header]. Граница **Swift → Objective-C**, собственный код, ожидаемая реализация по типу MWKDataStore; runtime-подмена не доказывается. nil прерывает init. |
| E10 | `-[MWKDataStore fetchOrCreateArticleWithURL:]` [1028–1031][objc-fetch] → `-[MWKDataStore fetchOrCreateArticleWithURL:inManagedObjectContext:]` [995–1013][objc-fetch-context] | Строка 1030, сообщение self с viewContext. Ожидаемая внутренняя ObjC-цель по исходнику; проверяет language/title/key, получает или создаёт модель. Возврат модели позволяет продолжить E08. |
| E11 | `ArticleCoordinator.start()` [209–264][article-start] → внешняя `Task.init` и её operation [231–261][article-start] | Строка 231 регистрирует асинхронную работу после успешного init и настройки VC. Запуск operation — возможный переход через Swift concurrency runtime, не синхронный вызов из start. return true:263 не означает завершение push. |
| E12 | operation внешней Task [231–261][article-start] → `ArticleTabCoordinating.trackArticleTab(articleViewController:)` [32–116][track] | Строка 232, await. Метод extension протокола, соответствие ArticleCoordinator указано на [151][article-type]; собственного override здесь нет. Ожидаемая цель при данном конкретном self. Привязывает coordinator, обрабатывает текущую/новую вкладку; guards и catch могут завершить метод без записи вкладки. |
| E13 | operation внешней Task после await [232–261][article-start] → вложенная `Task.init` и её `@MainActor` operation [234–260][article-start] | Строка 234; возможный асинхронный вход через runtime. Вложенная Task создаётся после возврата trackArticleTab, в том числе после его раннего return/catch. Не ребро из тела trackArticleTab. |
| E14 | вложенная `@MainActor` operation [234–260][article-start] → внешняя `UINavigationController.pushViewController(_:animated:)` | Строка 257, default ветка tabConfig; прямой внешний вызов UIKit, передан созданный articleVC. **Экран направлен на открытие**. Альтернативные ветки вызывают setViewControllers на 243/254. |
| E15 | UIKit lifecycle при показе → `ArticleViewController.viewWillAppear(_:)` [506–513][will-appear] | Возможный внешний callback UIKit; это override, а не прямой вызов из push. Подготовка view через viewDidLoad [482–504][did-load] также внешний lifecycle. |
| E16 | `ArticleViewController.viewWillAppear(_:)` [506–513][will-appear] → `loadIfNecessary()` [732–737][load] | Строка 510, прямой установленный внутренний вызов. |
| E17 | `loadIfNecessary()` [732–737][load] → `ArticleViewController.load()` [739–746][load] | Строка 736, только state == .initial (начальное значение на [463][initial-state]). Установлен, условный. |
| E18 | `ArticleViewController.load()` [739–746][load] → `setupPageContentServiceJavaScriptInterface(with: () -> Void)` [1668–1679][js-interface] | Строка 742, передаёт completion [742–745][load]. Установлен, внутренний; нужная перегрузка определяется типом параметра. |
| E19 | `setupPageContentServiceJavaScriptInterface(with: () -> Void)` [1668–1679][js-interface] → completion из `load()` [742–745][load] | Строка 1678: явный синхронный вызов после настройки; guard siteURL:1669 может оборвать путь. Это **не внешний асинхронный callback**, несмотря на @escaping. |
| E20 | completion из `load()` [742–745][load] → `ArticleViewController.loadPage(cachePolicy:revisionID:)` [898–918][load-page] | Строка 744, прямой установленный внутренний вызов; обычный путь isRestoringState == false, cachePolicy nil. |
| E21 | `loadPage(cachePolicy:revisionID:)` [898–918][load-page] → `ArticleFetcher.mobileHTMLRequest(articleURL:revisionID:scheme:cachePolicy:isPageView:)` [348–371][request] | Строка 903, try?; запрос со schemeHandler.scheme, isPageView true. Установленная внутренняя цель; ошибка означает showGenericError и return, E22 не происходит. |
| E22 | `loadPage(cachePolicy:revisionID:)` [898–918][load-page] → внешняя `WKWebView.load(_:)` | Строка 917, после успешного создания запроса. webView объявлен WKWebView и создан как WMFWebView [264–282][webview]; [WMFWebView.h:1–5][webview-header] задаёт ObjC-подкласс WKWebView. В WMFWebView.m нет override loadRequest. **Граница WebKit/веб-кода**, загрузка и исполнение HTML/JS здесь не доказаны. |

### Боковые вызовы, определяющие маршрут и границы

- E07 зависит от вызова `LinkCoordinator.destination(for:)` на строке 44;
  реализация [64–107][destination] проверяет проект, namespace, Main Page и host.
  Возврат .unknown ведёт к false:60. Если start вернул false, обработчик
  вызывает `navigate(to:)` на [SearchViewController.swift:165][search-binding].
  Это альтернативный маршрут, не ребро к ArticleCoordinator.
- На E05 semantic-ветка [101–104][open] вызывает
  `semanticResultTappedAction`, привязанный на
  [SearchViewController.swift:170–179][semantic]. Custom action на
  [152–153][search-binding] заменяет стандартный путь. Нельзя соединять эти
  ветви с LinkCoordinator как безусловные.
- Во время E18 метод вызывает другую перегрузку
  `setupPageContentServiceJavaScriptInterface(with: [String])` на 1677;
  она вызывает `ArticleWebMessagingController.setup(...)` на 1684
  ([1668–1685][js-interface]).
  Цель [ArticleWebMessagingController.swift:20–36][messaging] регистрирует
  обработчик сообщений WebKit:27 и вызывает `updateUserScripts(on:with:)`:30.
  Метод [43–63][scripts] передаёт WKUserScript в `addUserScript`:48/50/52/55.
  Это регистрация будущего веб-исполнения, не прямое исполнение JS.
- `WKWebViewConfiguration.setURLSchemeHandler(_:forURLScheme:)`
  на [ArticleViewController.swift:266][webview] регистрирует SchemeHandler
  для схемы app (создание на [242][article-init]).
  После E22 WebKit может обращаться к handler, но здесь маршрут заканчивается
  на внешнем запросе: загрузка HTML, сетевые callbacks и сообщения JS не
  объявлены установленными переходами до «статья отрисована».
- Objective-C здесь собственный код проекта, а не автоматически внешняя
  библиотека. Для E09–E10 указана ожидаемая ObjC-реализация по исходнику;
  отсутствие swizzling или runtime-подмены статически не доказано.

## Непрерывный участок для приёмки 5.3

**E05 → E06 → E07**, четыре узла без пропуска посредников:

1. `SearchResultsViewController.openArticle(for:needsNewTab:)`.
2. Замыкание `SearchViewController.searchResultsVC / vc.articleTappedAction`.
3. `LinkCoordinator.start()`.
4. `ArticleCoordinator.start()`.

Обязательные места вызова: ResultsList:106, SearchViewController:164,
LinkCoordinator:58. Для E05 анализатор обязан найти присваивание callback:149
на том же экземпляре results VC; для E06 и E07 — конкретные создаваемые
координаторы. Условия else/customAction/.article должны сохраняться.
E06 уже имеет доказательство из индекса:
`s:9Wikipedia15LinkCoordinatorC5startSbyF` в месте вызова и определения (1.1).
Это не переносит индексное подтверждение автоматически на E05/E07.

Приёмка: анализатор самостоятельно получает все три ребра, их источник и
цель, строки вызовов и основания; нельзя заменить E05 прямой стрелкой из
openArticle в LinkCoordinator, пропустить callback или объявить его
безусловным. В 5.3 отдельно сравнить **все E01–E22** с графом и записать
пропуски/лишние/неразрешённые переходы. Для внешних событий/Task ожидается
явная граница; искусственная прямая стрелка через runtime не эквивалентна
эталону. Для E09–E10 завышенная уверенность в динамической ObjC-цели
фиксируется отдельно. Побочные вызовы вне маршрута не включать в знаменатель
его полноты и не считать автоматически ошибками точности.

## Отложенный сценарий для эпика 8

**S2: удалить всю историю прочитанных статей с экрана поиска.**
Тот же SHA. Предусловия: история непуста, доступен dataStore. Действия:
показать историю, нажать кнопку очистки, подтвердить «Yes, delete all».
Отмена — обязательный отрицательный вариант. Не путать с удалением
recent search terms в SearchResultsViewController.

Резерв подтверждён наличием UI-регистрации
[SearchViewController.swift:118–125][holdout-button], обработчика
`deleteButtonPressed(_:)` и действия подтверждения
[604–618][holdout-entry], а также `deleteAll()`
[620–641][holdout-end]. Ожидаемый пользовательский исход: история чтения
очищена, список истории пуст; ошибки хранения и асинхронная очистка связанных
данных требуют отдельной оценки. Это **паспорт резерва**, не готовая
по-рёберная разметка и не набор примеров для настройки.

До итогового прогона 8.1 вручную зафиксировать полную разметку S2,
включая target/action UIKit, подтверждение/отмену, работу с хранилищем,
асинхронные продолжения и ошибки. Затем зафиксировать одну версию
анализатора, обработать S1 и S2 без подстройки под S2 и опубликовать метрики
раздельно. До ответов ИИ в 8.2 зафиксировать вопросы и критерии для каждого.
До этого настройку правил вести только по S1 и примерам 1.3.

[search-binding]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchViewController.swift#L129-L169
[hosting]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchResultsViewController.swift#L560-L565
[make-model]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchResultsViewController%2BResultsList.swift#L26-L54
[model-init]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/WMFComponents/Sources/WMFComponents/Components/Search/Results/WMFSearchResultsViewModel.swift#L158-L189
[embed]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchResultsViewController.swift#L196-L235
[list]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/WMFComponents/Sources/WMFComponents/Components/Search/Results/WMFSearchResultsView.swift#L58-L82
[row]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/WMFComponents/Sources/WMFComponents/Components/Search/Results/WMFSearchResultRow.swift#L29-L43
[tap]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/WMFComponents/Sources/WMFComponents/Components/Search/Results/WMFSearchResultsViewModel.swift#L438-L442
[open]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchResultsViewController%2BResultsList.swift#L100-L108
[link-start]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/LinkCoordinator.swift#L42-L62
[article-start]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleCoordinator.swift#L209-L264
[article-init]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleViewController.swift#L230-L251
[objc-fetch]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/MWKDataStore.m#L1028-L1031
[objc-header]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/MWKDataStore.h#L99-L103
[objc-fetch-context]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/MWKDataStore.m#L995-L1013
[track]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleCoordinator.swift#L32-L116
[article-type]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleCoordinator.swift#L151-L151
[will-appear]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleViewController.swift#L506-L513
[did-load]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleViewController.swift#L482-L504
[load]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleViewController.swift#L732-L746
[initial-state]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleViewController.swift#L463-L463
[js-interface]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleViewController.swift#L1668-L1685
[load-page]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleViewController.swift#L898-L918
[request]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleFetcher.swift#L348-L371
[webview]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleViewController.swift#L264-L282
[webview-header]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/WMFWebView.h#L1-L5
[destination]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/LinkCoordinator.swift#L64-L107
[semantic]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchViewController.swift#L170-L179
[messaging]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleWebMessagingController.swift#L20-L36
[scripts]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/ArticleWebMessagingController.swift#L43-L63
[holdout-button]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchViewController.swift#L118-L125
[holdout-entry]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchViewController.swift#L604-L618
[holdout-end]: https://github.com/wikimedia/wikipedia-ios/blob/dfec36ca8bb4656dffb16ec4ab781987478d087a/Wikipedia/Code/SearchViewController.swift#L620-L641

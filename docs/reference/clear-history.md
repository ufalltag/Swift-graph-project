<!--
  clear-history.md
  Swift Graph

  Created by Fayrushin Tagir on 2026-12-15.
-->

# S2. Очистка истории чтения из поиска

Ручной эталон для [Wikipedia dfec36ca8bb4656dffb16ec4ab781987478d087a](https://github.com/wikimedia/wikipedia-ios/tree/dfec36ca8bb4656dffb16ec4ab781987478d087a).
Граница измерения проходит от регистрации кнопки до вызовов служб очистки,
отображения ошибки и журналирования. Для основной операции включён цикл Core Data.
Учитываем вызовы по местам в коде один раз независимо от числа итераций.
Оформление, локализация, чтение и запись свойств, внутренности вспомогательных
служб и подписка на обновление UI вне счёта. Условия ниже обязательны при чтении
маршрута. established означает известную цель при достижении места вызова.

- P = Wikipedia/Code/SearchViewController.swift
- B = WMF Framework/NSManagedObjectContext+History.swift
- T = Wikipedia/Code/UIViewController+WMFAlerts.swift
- W = WMFData/Sources/WMFData/Data Controllers/Shared/WMFPageViewsDataController.swift
- Y = WMFData/Sources/WMFData/Data Controllers/Year In Review/WMFYearInReviewDataController.swift
- U = WMFComponents/Sources/WMFComponents/Components/History/WMFHistoryViewModel.swift

P548–582,659–681. История видна и непуста, поиск неактивен.
P118 — lazy-замыкание, P119–124 связывает self с селектором P604.
После нажатия P604 создаёт action sheet. Деструктивный action получает
замыкание P612. Отмена P614 не имеет обработчика и не ведёт к P620.
При подтверждении без живого self вызова тоже нет. P621 без dataStore
завершает работу до обеих очисток.

B6–19,31–35,44–48. Выборка до 500 статей с viewedDate != nil.
В синхронном блоке B11 для каждой сбрасываются дата и флаг просмотра.
После save и reset следующая выборка повторяет цикл до пустого результата.
Успех P624 очищает sections, U40–42 устанавливает isEmpty. При ошибке
fetch или save управление переходит на P626 (T24–25), без P624.
Ранее сохранённые пакеты могут остаться изменёнными.

P628 после обеих ветвей передаёт работу Task. Первый await удаляет темы,
категории и просмотры (W284–306), затем публикуется уведомление при успехе.
Ошибка создания контроллера или очистки ведёт к P633. После успеха или
обработки ошибки второй блок удаляет персонализацию для readingHistory
(Y933–954, фильтр источника), ошибка ведёт к P638. На P636 два вызова.

Поля таблицы задают ID, место, источник, цель, вид, определённость и границу.
Буква с номером указывает на строку. Имена API без номера обозначают внешние узлы.

| ID | Место | Откуда | Куда | Вид | Статус | Граница |
|---|---|---|---|---|---|---|
| H01 | P119 | P118 | UIBarButtonItem.init | call | established | external |
| H02 | P119 | P118 | P604 | register_callback | established | external |
| H03 | P604 | UIBarButtonItem.action | P604 | event_delivery | possible | external |
| H04 | P605 | P604 | UIAlertController.init | call | established | external |
| H05 | P610 | P604 | UIAlertAction.init | call | established | external |
| H06 | P610 | P604 | P612 | register_callback | established | external |
| H07 | P610 | P604 | UIAlertController.addAction | call | established | external |
| H08 | P614 | P604 | UIAlertAction.init | call | established | external |
| H09 | P614 | P604 | UIAlertController.addAction | call | established | external |
| H10 | P617 | P604 | UIViewController.present | call | established | external |
| H11 | P612 | UIAlertAction.handler | P612 | event_delivery | possible | external |
| H12 | P612 | P612 | P620 | call | established | internal |
| H13 | P623 | P620 | B5 | call | established | internal |
| H14 | B9 | B5 | NSManagedObjectContext.fetch | call | established | external |
| H15 | B11 | B5 | autoreleasepool | call | established | external |
| H16 | B11 | B5 | B11 | register_callback | established | external |
| H17 | B11 | autoreleasepool | B11 | invoke_callback | established | external |
| H18 | B13 | B11 | B44 | call | established | internal |
| H19 | B15 | B11 | NSManagedObjectContext.save | call | established | external |
| H20 | B16 | B11 | NSManagedObjectContext.reset | call | established | external |
| H21 | B18 | B5 | NSManagedObjectContext.fetch | call | established | external |
| H22 | P626 | P620 | T24 | call | established | internal |
| H23 | P628 | P620 | Task.init(name:priority:operation:) | call | established | external |
| H24 | P628 | P620 | P628 | register_callback | established | external |
| H25 | P628 | Task.init(name:priority:operation:) | P628 | async_start | possible | external |
| H26 | P630 | P628 | W149 | call | established | internal |
| H27 | P631 | P628 | W284 | call | established | internal |
| H28 | P633 | P628 | DDLogError | call | established | external |
| H29 | P636 | P628 | Y91 | call | established | internal |
| H30 | P636 | P628 | Y933 | call | established | internal |
| H31 | P638 | P628 | DDLogError | call | established | external |

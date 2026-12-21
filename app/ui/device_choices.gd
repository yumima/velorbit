class_name DeviceChoices
## The fixed entries of the Devices tab's choices, before the scanned devices: the fake trainer
## and none, the trainer's own power, where the cadence comes from (R72, R422).

const FAKE_TRAINER: int = -1
## No trainer: a power meter alone moves the rider (R422).
const NO_TRAINER: int = -2
const NONE: int = -1
## The cadence choices that are no sensor, by the core's name; sensors have their scan index.
const CADENCE_SOURCES: Dictionary[int, String] = {
	-1: "automatic",
	-2: "trainer",
	-3: "power_meter",
}


## Starts the `options`, by role, afresh with their fixed entries alone.
static func fill(options: Dictionary[String, OptionButton]) -> void:
	_fill(options[DevicesTab.TRAINER], [FAKE_TRAINER, NO_TRAINER])
	_fill(options[DevicesTab.POWER_METER], [NONE])
	_fill(options[DevicesTab.CADENCE], CADENCE_SOURCES.keys())
	_fill(options[DevicesTab.HEART_RATE], [NONE])
	_fill(options[DevicesTab.CONTROLLER], [NONE])
	label(options)


## Names the fixed entries of the `options`, by role, in the interface language.
static func label(options: Dictionary[String, OptionButton]) -> void:
	# i18n-begin
	var texts: Dictionary[String, Array] = {
		DevicesTab.TRAINER: ["Fake trainer (200 W, for testing)", "None (power meter only)"],
		DevicesTab.POWER_METER: ["From trainer"],
		DevicesTab.CADENCE: ["Automatic", "Trainer", "Power meter"],
		DevicesTab.HEART_RATE: ["None"],
		DevicesTab.CONTROLLER: ["None (keyboard: ↑ / ↓)"],
	}
	# i18n-end
	for role: String in texts:
		for i: int in range(texts[role].size()):
			var text: String = texts[role][i]
			options[role].set_item_text(i, TranslationServer.translate(text))


## Whether the choice has a scanned device called `device_name`, by the scan's `names`.
static func lists(
	option: OptionButton, names: Dictionary[int, String], device_name: String
) -> bool:
	for i: int in range(option.item_count):
		var index: int = option.get_item_metadata(i)
		if names.get(index, "") == device_name:
			return true
	return false


## Takes out the entry whose metadata is `gone`, if there is one.
static func remove(option: OptionButton, gone: int) -> void:
	for i: int in range(option.item_count):
		if option.get_item_metadata(i) == gone:
			option.remove_item(i)
			return


## Chooses the entry whose metadata is `chosen`; false without one.
static func select(option: OptionButton, chosen: int) -> bool:
	for i: int in range(option.item_count):
		if option.get_item_metadata(i) == chosen:
			option.select(i)
			return true
	return false


## Chooses the nearest trainer scanned, if any, or none for a rider `without` one (R422).
static func select_trainer(option: OptionButton, without: bool) -> void:
	var first: int = DeviceItem.first_scanned(option)
	if without:
		select(option, NO_TRAINER)
	elif first >= 0:
		option.select(first)


## A search that found only a part of the trainer or power meter in use, or on its way, takes
## that one's readings (R422): it does not move the device to another role, unless it failed in
## its own.
static func leave_linked(
	orqwa: OrqwaApp, option: OptionButton, role: String, states: Dictionary[String, String]
) -> void:
	var chosen: int = option.get_selected_metadata()
	if orqwa == null or chosen < 0:
		return
	var by: String = orqwa.linked_as(chosen)
	if not by.is_empty() and states[by] != "failed":
		select_source(option, role == DevicesTab.CADENCE, by)


## Chooses the readings of the device `by` ("trainer" or "power_meter") in a power or cadence
## choice.
static func select_source(option: OptionButton, cadence: bool, by: String) -> void:
	var chosen: int = NONE
	if cadence:
		chosen = CADENCE_SOURCES.find_key(by)
	select(option, chosen)


static func _fill(option: OptionButton, entries: Array) -> void:
	option.clear()
	for entry: int in entries:
		option.add_item("")
		option.set_item_metadata(option.item_count - 1, entry)

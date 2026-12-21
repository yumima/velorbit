extends SceneTree
## Headless checks of riding on a power meter without a trainer under Devices (R422).
## Run: godot --headless --path app -s res://tests/power_meter_smoke.gd

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_power_meter_without_trainer()
	if not _failed:
		print("POWER METER SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## A stationary bike's power meter (R422): found, it can be used without a trainer, not even the
## fake one, and a bike listed as trainer and power meter counts as one device found.
func _power_meter_without_trainer() -> void:
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	var trainer: OptionButton = tab._options[DevicesTab.TRAINER]
	var meter: Dictionary = {
		"index": 0,
		"name": "Stages 12345",
		"kind": "power_meter",
		"model": null,
		"rssi": -50,
		"remembered": false,
		"part_of": "",
	}
	tab._on_devices_found([meter])
	_check(_chosen(trainer) == DevicesTab.FAKE_TRAINER, "no meter in use yet")
	tab._expected[DevicesTab.POWER_METER] = "Stages 12345"
	tab._set_state(DevicesTab.POWER_METER, "connected")
	tab._on_devices_found([meter])
	_check(_chosen(trainer) == DevicesTab.NO_TRAINER, "the meter alone")
	# A trainer nearby is offered, not taken: the rider rides on the meter.
	var bike: Dictionary = {
		"index": 1,
		"name": "Stages Bike",
		"kind": "trainer",
		"model": null,
		"rssi": -55,
		"remembered": false,
		"part_of": "",
	}
	var its_meter: Dictionary = bike.duplicate()
	its_meter.merge({"index": 2, "kind": "power_meter", "part_of": "trainer"}, true)
	tab._on_devices_found([meter, bike, its_meter])
	_check(_chosen(trainer) == DevicesTab.NO_TRAINER, "still the meter alone")
	_check(tab._scan_label.text == "2 found", "one bike, one meter: %s" % tab._scan_label.text)
	var list: FoundDevices = tab.find_children("*", "FoundDevices", true, false)[0]
	_check(
		(
			_lines(list)
			== PackedStringArray(
				[
					"Smart trainer | Stages Bike | Strong signal | Connect",
					"Power meter | Stages Bike | Strong signal | Use instead",
				]
			)
		),
		"the bike as either: %s" % _lines(list)
	)
	# With a trainer in use, the choice stays the trainer's.
	tab._expected[DevicesTab.TRAINER] = "Stages Bike"
	trainer.select(DeviceItem.first_scanned(trainer))
	tab._on_devices_found([meter, bike])
	_check(_chosen(trainer) == 1, "the trainer in use stays chosen")
	tab.free()


static func _chosen(option: OptionButton) -> int:
	var chosen: int = option.get_selected_metadata()
	return chosen


## The list's lines, each cell's text joined.
static func _lines(list: FoundDevices) -> PackedStringArray:
	var cells: PackedStringArray = PackedStringArray()
	for cell: Node in list.get_children():
		if cell.is_queued_for_deletion():
			continue
		var text: String = cell.get("text")
		cells.append(text)
	var lines: PackedStringArray = PackedStringArray()
	for i: int in range(0, cells.size(), list.columns):
		lines.append(" | ".join(cells.slice(i, i + list.columns)))
	return lines


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("POWER METER SMOKE TEST FAILED: " + what)
		_failed = true

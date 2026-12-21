extends SceneTree
## Headless checks of the page that copies a rider between devices (R423).
## Run: godot --headless --path app -s res://tests/copy_rider_smoke.gd

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_steps()
	_changes()
	_opened()
	if not _failed:
		print("COPY RIDER SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## Each stage shows its own part of the page only.
func _steps() -> void:
	var dialog: CopyRiderDialog = CopyRiderDialog.new()
	root.add_child(dialog)
	dialog.show_view({"stage": "searching", "devices": PackedStringArray()})
	_check(dialog._search.visible and dialog._nobody.visible, "looking for devices")
	_check(not dialog._compare.visible and not dialog._review.visible, "nothing else yet")
	(
		dialog
		. show_view(
			{
				"stage": "searching",
				"devices": PackedStringArray(["Yuki · Linux"]),
				"ids": PackedStringArray(["a1"]),
			}
		)
	)
	var button: Button = dialog._devices.get_child(0)
	_check(button.text == "Yuki · Linux" and not button.disabled, "a device to choose")
	dialog.show_view({"stage": "comparing", "code": 1234, "other": "Yuki · Linux"})
	_check(dialog._compare.visible and dialog._code.text == "001 234", dialog._code.text)
	_check(not dialog._same.disabled and not dialog._waiting.visible, "to be confirmed")
	dialog.show_view({"stage": "comparing", "code": 1234, "confirmed": true})
	_check(dialog._same.disabled and dialog._waiting.visible, "the other device is waited for")
	dialog.show_view({"stage": "searching", "ending": "there"})
	_check(dialog._notice.visible and dialog._search.visible, "told why it ended")
	dialog.show_view({"stage": "searching", "ending": "there", "rider": "Yuki", "offered": true})
	_check(dialog._review.visible and dialog._offer.disabled, "what was sent is still there")
	dialog.show_view({"stage": "paired", "problem": "newer"})
	_check(dialog._review.visible and dialog._take.disabled, "nothing usable to get")
	_check(not dialog._notice.text.is_empty(), "and why")
	dialog.free()


## What differs is listed with its values, and only what is checked is taken.
func _changes() -> void:
	var dialog: CopyRiderDialog = CopyRiderDialog.new()
	root.add_child(dialog)
	var changes: Array = [
		{
			"part": "rider",
			"kind": "rider",
			"differences":
			[
				{"field": "weight", "mass": true, "here": 70.0, "there": 68.0},
				{"field": "ftp", "mass": false, "here": 200.0, "there": 255.0},
				{"field": "power_zones", "mass": false, "here": null, "there": null},
			],
		},
		{"part": "bike:0", "kind": "bike", "name": "Aethos", "new": true, "differences": []},
	]
	dialog.list_changes(changes, false)
	var details: Label = dialog._changes.get_child(1).get_child(0)
	_check(
		details.text == "Weight: 70.0 kg → 68.0 kg  ·  FTP: 200 W → 255 W  ·  Power zones",
		details.text
	)
	_check(dialog._boxes["bike:0"].text == "Bike: Aethos", dialog._boxes["bike:0"].text)
	dialog._boxes["rider"].button_pressed = false
	_check(dialog._checked() == PackedStringArray(["bike:0"]), "only the bike")
	dialog.list_changes(changes, true)
	_check(dialog._checked() == PackedStringArray(["bike:0"]), "still only the bike")
	details = dialog._changes.get_child(1).get_child(0)
	_check(details.text.begins_with("Weight: 154.3 lb → 149.9 lb"), details.text)
	dialog._boxes["bike:0"].button_pressed = false
	_check(dialog._take.disabled, "nothing checked, nothing to get")
	dialog.free()


## The page is looked for on the network only while it is open.
func _opened() -> void:
	var orqwa: OrqwaApp = OrqwaApp.new()
	root.add_child(orqwa)
	var dialog: CopyRiderDialog = CopyRiderDialog.new()
	root.add_child(dialog)
	dialog.bind(orqwa)
	_check(orqwa.copying().is_empty(), "closed")
	dialog.open()
	var stage: String = orqwa.copying().get("stage", "")
	_check(stage == "searching", "open")
	_check(dialog._nobody.visible or dialog._devices.get_child_count() > 0, "looking")
	dialog.hide()
	_check(orqwa.copying().is_empty(), "closed again")
	dialog.free()
	orqwa.free()


func _check(ok: bool, what: String) -> void:
	if not ok:
		_failed = true
		push_error("copy rider: %s" % what)

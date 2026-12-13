extends SceneTree
## Headless checks of the rider's bikes (R376): the bike form and its drawing, keeping, riding
## and deleting bikes, and the bikes in the profile tab.
## Run: godot --headless --path app -s res://tests/bike_smoke.gd

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var app: OrqwaApp = OrqwaApp.new()
	root.add_child(app)
	await _first_bike(app)
	await _bike_form(app)
	await _bikes_kept(app)
	_bike_during_ride(app)
	app.free()
	if not _failed:
		print("BIKE SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## Every rider has a bike to ride, a road bike, before they define one.
func _first_bike(app: OrqwaApp) -> void:
	var bikes: Array = app.bikes()
	_check(bikes.size() >= 1, "a rider has a bike: %s" % [bikes])
	var active: Array = bikes.filter(
		func(bike: Dictionary) -> bool: return bike.get("active", false) == true
	)
	_check(active.size() == 1, "one bike is ridden: %s" % [bikes])
	var choices: Dictionary = app.bike_choices()
	var kinds: Array = choices.get("kinds", [])
	var cassettes: Array = choices.get("cassettes", [])
	_check(kinds.size() == 7 and cassettes.size() >= 10, "kinds and cassettes to choose from")
	await process_frame


## The form offers what the bike's type allows, reads the rider's own teeth and draws the bike.
func _bike_form(app: OrqwaApp) -> void:
	var dialog: BikeDialog = BikeDialog.new()
	root.add_child(dialog)
	var choices: Dictionary = app.bike_choices()
	var first: Dictionary = app.bikes()[0]
	dialog.edit(first, choices, false)
	var shown: Dictionary = dialog.bike()
	_check(
		_is(shown, "kind", "road") and _is(shown, "position", "hoods"), "a road bike: %s" % shown
	)
	var kind: OptionButton = dialog.get("_kind")
	var on_drops: Dictionary = first.duplicate()
	on_drops["position"] = "drops"
	dialog.edit(on_drops, choices, false)
	kind.select(3)
	kind.item_selected.emit(3)
	shown = dialog.bike()
	_check(
		_is(shown, "kind", "gravel") and _is(shown, "position", "drops"),
		"the position ridden in is kept, the form does not ask it (R388): %s" % shown
	)
	kind.select(5)
	kind.item_selected.emit(5)
	shown = dialog.bike()
	_check(
		_is(shown, "kind", "mountain") and _is(shown, "position", "tops"),
		"a flat bar sits upright: %s" % shown
	)
	kind.select(2)
	kind.item_selected.emit(2)
	shown = dialog.bike()
	_check(_is(shown, "position", "aero"), "a time-trial bike on its aero bars: %s" % shown)
	var cassette: OptionButton = dialog.get("_cassette")
	var own: LineEdit = dialog.get("_own_cassette")
	var listed: PackedInt32Array = dialog.bike()["cassette"]
	_check(not own.visible, "a listed cassette says its teeth once, in the list (R387)")
	cassette.select(cassette.item_count - 1)
	cassette.item_selected.emit(cassette.item_count - 1)
	var started: PackedInt32Array = dialog.bike()["cassette"]
	_check(
		own.visible and started == listed,
		"Custom shows the teeth beside the list, from the cassette chosen before: %s" % own.text
	)
	_check(
		own.get_parent() == cassette.get_parent(),
		"on the list's own row, so the form does not grow out of sight"
	)
	var rings: OptionButton = dialog.get("_chainrings")
	var own_rings: LineEdit = dialog.get("_own_chainrings")
	rings.select(rings.item_count - 1)
	rings.item_selected.emit(rings.item_count - 1)
	own_rings.text = "53/38"
	own_rings.text_changed.emit(own_rings.text)
	var custom_rings: PackedInt32Array = dialog.bike()["chainrings"]
	_check(
		custom_rings == PackedInt32Array([38, 53]),
		"chainrings of the rider's own: %s" % custom_rings
	)
	own_rings.text = "50/34"
	own_rings.text_changed.emit(own_rings.text)
	own.text = "28, 11 13 15-17 19 21 24"
	own.text_changed.emit(own.text)
	var teeth: PackedInt32Array = dialog.bike()["cassette"]
	_check(
		teeth == PackedInt32Array([11, 13, 15, 17, 19, 21, 24, 28]),
		"the rider's own cassette, smallest first: %s" % teeth
	)
	var gears: Label = dialog.get("_gears")
	_check(
		gears.text == "Chainring: 50/34, Cassette: 11-28, Crank Len: 172.5 mm",
		"the drivetrain as riders write it (R389): %s" % gears.text
	)
	var drawing: BikeDrawing = dialog.get("_drawing")
	var drawn: Dictionary = drawing.bike
	_check(_is(drawn, "kind", "time_trial"), "the drawing follows the form")
	var crank: OptionButton = dialog.get("_crank")
	var own_crank: SpinBox = dialog.get("_own_crank")
	var first_crank: float = first.get("crank_length_m", 0.0)
	var shown_crank: float = dialog.bike()["crank_length_m"]
	_check(is_equal_approx(shown_crank, first_crank), "the bike's own cranks: %s" % shown_crank)
	_check(not own_crank.visible, "listed cranks need no length written")
	crank.select(crank.item_count - 1)
	crank.item_selected.emit(crank.item_count - 1)
	own_crank.value = 168.0
	shown_crank = dialog.bike()["crank_length_m"]
	_check(
		own_crank.visible and is_equal_approx(shown_crank, 0.168),
		"cranks of the rider's own length, beside the list (R387): %s" % shown_crank
	)
	var shifting: OptionButton = dialog.get("_shifting")
	var mode: String = dialog.bike()["shifting"]
	_check(mode == "synchronized", "a bike shifts synchronized unless told (R386): %s" % mode)
	shifting.select(2)
	shifting.item_selected.emit(2)
	mode = dialog.bike()["shifting"]
	_check(mode == "manual", "or by hand: %s" % mode)
	var grizl: Dictionary = {"name": "Grizl", "kind": "gravel"}
	grizl["chainrings"] = PackedInt32Array([40])
	grizl["cassette"] = PackedInt32Array([11, 13, 15, 17, 19, 21, 24, 28, 33, 39, 45, 51])
	grizl["crank_length_m"] = 0.165
	dialog.edit(grizl, choices, false)
	_check(
		(
			cassette.get_item_text(cassette.selected).begins_with("SunRace 11-51")
			and crank.get_item_text(crank.selected) == "165 mm"
		),
		"a Canyon Grizl's 1× 40 over SunRace's 11-51 on 165 mm cranks is on the lists"
	)
	_check(shifting.disabled, "one chainring: no front derailleur to shift")
	cassette.select(cassette.item_count - 1)
	cassette.item_selected.emit(cassette.item_count - 1)
	own.text = ""
	own.text_changed.emit(own.text)
	_check(dialog.get_ok_button().disabled, "no cassette, nothing to save")
	await process_frame
	dialog.free()


## A new bike is kept and ridden, the rider can ride another, and the last bike stays.
func _bikes_kept(app: OrqwaApp) -> void:
	var first: Dictionary = app.bikes()[0]
	var first_id: String = first["id"]
	var gravel: Dictionary = first.duplicate()
	gravel.erase("id")
	gravel["name"] = "Gravel check"
	gravel["kind"] = "gravel"
	gravel["brand"] = "Open"
	gravel["colour"] = Color(0.75, 0.25, 0.12)
	gravel["chainrings"] = PackedInt32Array([40])
	var id: String = app.save_bike("", gravel)
	var bikes: Array = app.bikes()
	var kept: Array = bikes.filter(func(bike: Dictionary) -> bool: return _is(bike, "id", id))
	_check(not id.is_empty() and kept.size() == 1, "the new bike is kept: %s" % [bikes])
	if kept.is_empty():
		return
	var saved: Dictionary = kept[0]
	var colour: Color = saved["colour"]
	var ridden: bool = saved.get("active", false)
	_check(ridden and _is(saved, "brand", "Open"), "and ridden: %s" % saved)
	_check(colour.to_html(false) == Color(0.75, 0.25, 0.12).to_html(false), "in its colour")
	var tab: ProfileTab = ProfileTab.new()
	root.add_child(tab)
	tab.bind(app)
	await process_frame
	var cards: HFlowContainer = tab.get("_bikes")
	var drawings: Array[Node] = cards.find_children("*", "BikeDrawing", true, false)
	_check(drawings.size() == bikes.size(), "a drawing per bike: %d" % drawings.size())
	app.use_bike(first_id)
	var again: Dictionary = app.bikes()[0]
	var riding: bool = again.get("active", false)
	_check(riding, "the rider rides another bike")
	app.delete_bike(id)
	_check(app.bikes().size() == bikes.size() - 1, "a bike is deleted")
	if app.bikes().size() == 1:
		app.delete_bike(first_id)
		_check(app.bikes().size() == 1, "the last bike stays")
	tab.free()


## The ride settings change the bike ridden and the position on it (R376), straight into the core.
func _bike_during_ride(app: OrqwaApp) -> void:
	var tab: RideProfile = RideProfile.new()
	root.add_child(tab)
	tab.bind(app)
	tab.edit(app.profile())
	var position: OptionButton = tab.get("_position")
	_check(position.item_count == 3, "a road bike's three positions: %d" % position.item_count)
	position.select(2)
	position.item_selected.emit(2)
	var ridden: Dictionary = app.bikes()[0]
	_check(_is(ridden, "position", "drops"), "in the drops now: %s" % ridden)
	tab.free()


func _is(dictionary: Dictionary, key: String, value: String) -> bool:
	var found: String = dictionary.get(key, "")
	return found == value


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("BIKE SMOKE TEST FAILED: " + what)
		_failed = true

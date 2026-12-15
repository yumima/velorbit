extends SceneTree
## Headless check of the Public library in Courses (R346): My routes and the Public library
## share the screen, switched in place of the title and remembered; the library offers its own
## actions and chips, its route dialog says who made a route and where it starts, and adds it
## to My routes or opens the course made of it; cards tell a route ridden or kept. Cards are
## made up here, so no catalogue is needed; opening the library may ask for it in the
## background, which nothing here waits for.
## Run: godot --headless --path app -s res://tests/library_smoke.gd

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var orqwa: OrqwaApp = OrqwaApp.new()
	root.add_child(orqwa)
	var was_public: bool = orqwa.courses_view().get("public", false)
	orqwa.set_courses_public(false)
	var tab: CoursesTab = CoursesTab.new()
	root.add_child(tab)
	tab.theme = UiTheme.build()
	tab.size = Vector2(1600, 900)
	tab.bind(orqwa)
	await process_frame

	var finder: LibraryFinder = tab.get("_library")
	var switch: HBoxContainer = finder.switch
	var mine: Button = switch.get_child(0)
	var public: Button = switch.get_child(1)
	var import_button: Button = tab.get("_import_button")
	_check(
		mine.text == "My routes" and public.text == "Public library",
		"the two collections: %s, %s" % [mine.text, public.text]
	)
	_check(mine.button_pressed and not public.button_pressed, "My routes first")
	_check(import_button.visible and not finder.actions.visible, "My routes' own actions")
	_check(_chip(tab, "3D") != null, "My routes filters by type")

	public.pressed.emit()
	await process_frame
	_check(_public_view(tab), "the Public library shows")
	_check(public.button_pressed and not mine.button_pressed, "one collection at a time")
	_check(not import_button.visible and finder.actions.visible, "the library's own actions")
	var remembered: bool = orqwa.courses_view()["public"]
	_check(remembered, "the choice is remembered")
	_check(_chip(tab, "3D") == null, "the library's routes are all 3D: no type chips")
	_check(_chip(tab, "Not ridden yet") != null, "routes not ridden yet can be found")
	var groups: PackedStringArray = orqwa.course_library_choices()["groups"]
	_check("collection" in groups, "grouped by collection (R368): %s" % [groups])
	tab.call("_select", tab.get("_group"), "collection")
	tab.call("_add_group", {"group": "France 2024", "label": "France 2024", "courses": []})
	tab.call("_add_group", {"group": "none", "label": "", "courses": []})
	var gallery: Node = tab.get("_gallery")
	var headers: PackedStringArray = _labels(gallery)
	_check(
		headers.has("France 2024") and headers.has("Not in a collection"),
		"groups named after their collections: %s" % [headers]
	)
	var search: LineEdit = tab.get("_search")
	_check(search.placeholder_text.contains("place"), "searched by place too")

	var dialog: LibraryRouteDialog = finder.get("_dialog")
	# Asked for, not downloaded here.
	dialog.ride_wanted.disconnect(finder._take.bind(true))
	dialog.add_wanted.disconnect(finder._take.bind(false))
	var wanted: Array[String] = []
	dialog.ride_wanted.connect(func(_card: Dictionary) -> void: wanted.append("ride"))
	dialog.add_wanted.connect(func(_card: Dictionary) -> void: wanted.append("add"))
	var route: Dictionary = _card("")
	finder.open(route)
	var byline: Label = dialog.get("_byline")
	_check(
		(
			byline.text.contains("By Yu")
			and byline.text.contains("Starts in Girona, Cataluña")
			and byline.text.contains("Loop")
		),
		"who made it and where it starts: %s" % byline.text
	)
	var add: Button = dialog.get("_add")
	_check(dialog.get_ok_button().text == "Ride this route", "a new route can be ridden (R370)")
	_check(add.visible and add.text == "Add to My routes", "or added for later")
	dialog.get_ok_button().pressed.emit()
	finder.open(route)
	add.pressed.emit()
	_check(wanted == ["ride", "add"], "what was asked for: %s" % [wanted])
	_check(not dialog.visible, "adding goes back to the library")

	var opened: Array[String] = []
	dialog.own_wanted.connect(func(path: String) -> void: opened.append(path))
	finder.open(_card("/courses/rocacorba.oqc"))
	_check(dialog.get_ok_button().text == "Ride this route", "a kept route is ridden the same way")
	_check(not add.visible, "and is not added again")
	dialog.get_ok_button().pressed.emit()
	_check(opened == ["/courses/rocacorba.oqc"], "the rider's own course opens: %s" % [opened])
	dialog.hide()

	var ridden: Dictionary = _card("/courses/rocacorba.oqc")
	ridden["last_ridden_unix_s"] = 1_765_000_000.0
	var ridden_card: CourseCard = CourseCard.new(ridden, false)
	_check(_labels(ridden_card).has("Ridden"), "a ridden route says so")
	ridden_card.free()
	var kept_card: CourseCard = CourseCard.new(_card("/courses/rocacorba.oqc"), false)
	_check(_labels(kept_card).has("In My routes"), "a kept route says so")
	kept_card.free()
	var fresh: CourseCard = CourseCard.new(route, false)
	_check(
		not _labels(fresh).has("Ridden") and _labels(fresh).has("Girona"),
		"a new route shows where it starts"
	)
	fresh.free()

	_late_map(tab, finder)

	mine.pressed.emit()
	await process_frame
	_check(not _public_view(tab) and import_button.visible, "back to My routes")
	orqwa.set_courses_public(was_public)
	tab.free()
	orqwa.free()
	if not _failed:
		print("LIBRARY SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## A library card and the route's dialog take their map once it is drawn (R408).
func _late_map(tab: CoursesTab, finder: LibraryFinder) -> void:
	var route: Dictionary = _card("")
	# In two groups, as by country a route that crosses a border.
	for group: String in ["FR", "ES"]:
		tab.call("_add_group", {"group": group, "courses": [route]})
	finder.open(route)
	var id: String = route["path"]
	var cards: Dictionary = tab.get("_cards")
	var both: Array = cards[id]
	_check(both.size() == 2, "a card in each group")
	var maps: Array[PathCard] = []
	for shown: CourseCard in both:
		maps.append(shown.get("_path_card"))
	var card: PathCard = maps[0]
	var dialog: LibraryRouteDialog = finder.get("_dialog")
	var close_up: PathCard = dialog.get("_path_card")
	_check(not card.has_map() and not close_up.has_map(), "its line alone at first")
	var image: Image = Image.create_empty(8, 8, false, Image.FORMAT_RGBA8)
	tab.call("_on_map_drawn", id, image.save_png_to_buffer())
	_check(card.has_map() and close_up.has_map(), "both show the map once drawn")
	_check(maps[1].has_map(), "so does its card in the other group")
	dialog.hide()
	finder.open(route)
	_check(close_up.has_map(), "the map is there when opened again")
	dialog.hide()


## A card of `OrqwaApp.route_library()`, kept by the rider as `own` unless empty.
func _card(own: String) -> Dictionary:
	return {
		"path": "rwgps:trip-4",
		"name": "Rocacorba",
		"length_m": 71400.0,
		"elevation_gain_m": 1025.0,
		"max_grade": 14.0,
		"estimated_s": 9000.0,
		"last_ridden_unix_s": null,
		"countries": [],
		"track": PackedVector2Array([Vector2(0, 0), Vector2(100, 50), Vector2(0, 0)]),
		"profile": PackedVector2Array([Vector2(0, 70), Vector2(35000, 900), Vector2(71400, 70)]),
		"library":
		{
			"id": "rwgps:trip-4",
			"link": "https://ridewithgps.com/trips/4",
			"creator": "Yu",
			"place": "Girona",
			"region": "Cataluña",
			"shape": "loop",
			"added": "2026-12-07",
			"own": own,
		},
	}


func _public_view(tab: CoursesTab) -> bool:
	var public: bool = tab.get("_public_view")
	return public


## The texts of every label under `node`.
func _labels(node: Node) -> PackedStringArray:
	var texts: PackedStringArray = PackedStringArray()
	for child: Node in node.find_children("*", "Label", true, false):
		texts.append((child as Label).text)
	return texts


## The filter chip of `tab` that reads `text`, if any.
func _chip(tab: CoursesTab, text: String) -> Button:
	var grid: GridContainer = tab.get("_chips")
	for child: Node in grid.find_children("*", "Button", true, false):
		if (child as Button).text == text:
			return child as Button
	return null


func _check(ok: bool, what: String) -> void:
	if not ok:
		_failed = true
		push_error("FAILED: " + what)

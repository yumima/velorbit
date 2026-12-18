class_name RwgpsFinder
extends Node
# gdlint: disable=max-line-length
## How Courses gets a route from Ride with GPS: the rider's routes once it is connected (R335),
## otherwise a pasted link to a route shown to anyone (R341), or the site in the rider's own
## browser and the route they export there, taken from their Downloads folder as soon as its
## download has finished (R324).
## The Courses tab places [member button] and [member banner], and prepares what comes.

## The route file `path` is here, to prepare as the course `route_name`.
signal route_ready(path: String, route_name: String)
## The route picked was prepared as `course` (a `OrqwaApp.courses()` entry) before: that
## course is wanted.
signal course_wanted(course: Dictionary)
## Something to tell the rider in the tab's status line; empty clears it.
signal told(message: String)

## Where riders find routes on Ride with GPS, in their own browser.
const FIND_URL: String = "https://ridewithgps.com/find"
const PLATFORM: String = "rwgps"
## The platform's own name, which stays as it is in every language.
const PLATFORM_NAME: String = "Ride with GPS"
## A rider who has not exported a route within half an hour has moved on.
const WAIT_LIMIT_MS: int = 30 * 60 * 1000

## The button that starts it all.
var button: Button = Button.new()
## Shown while a route exported in the browser is waited for, with a way to stop.
var banner: HBoxContainer = HBoxContainer.new()
## Whether a route can be taken now. A downloaded file is given once, so the folder is only
## looked at then.
var can_take: Callable = func() -> bool: return true
var _orqwa: OrqwaApp
var _browser: RouteBrowser = RouteBrowser.new()
var _label: Label = Label.new()
var _timer: Timer = Timer.new()
## When the wait began, in milliseconds since start.
var _since: int = 0


func _init() -> void:
	button.text = tr("Ride with GPS")
	button.tooltip_text = tr(
		"Your routes on Ride with GPS once it is connected; otherwise the route a link you paste points to."
	)
	button.custom_minimum_size = Vector2(0, 44)
	button.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	button.pressed.connect(open)
	banner.add_theme_constant_override("separation", 16)
	_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	banner.add_child(_label)
	var stop: Button = Button.new()
	stop.text = tr("Stop waiting")
	stop.pressed.connect(stop_waiting)
	banner.add_child(stop)
	banner.hide()
	_timer.wait_time = 1.0
	_timer.timeout.connect(_on_tick)
	add_child(_timer)
	_browser.route_chosen.connect(_on_route_chosen)
	_browser.find_on_site.connect(find_on_site)
	_browser.course_wanted.connect(_on_course_wanted)
	add_child(_browser)


func _ready() -> void:
	button.icon = UiIcons.texture("search", 18, UiTheme.TEXT)


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_browser.bind(orqwa)


## Whether the rider is picking a route, from their own or by a link.
func picking() -> bool:
	return _browser.visible


## The rider's routes when Ride with GPS is connected; otherwise a link to paste.
func open() -> void:
	told.emit("")
	for platform: Dictionary in _orqwa.route_platforms():
		if platform.get("id", "") == PLATFORM:
			var platform_name: String = platform.get("name", PLATFORM_NAME)
			_browser.open(PLATFORM, platform_name)
			return
	_browser.open_link(PLATFORM, PLATFORM_NAME)


## Opens Ride with GPS in the rider's browser and waits for the route they export there to
## land in their Downloads folder.
func find_on_site() -> void:
	var downloads: String = OS.get_system_dir(OS.SYSTEM_DIR_DOWNLOADS)
	if downloads.is_empty() or not DirAccess.dir_exists_absolute(downloads):
		told.emit(
			tr("velo^orbit cannot find your Downloads folder. Export the route, then use Import.")
		)
		OS.shell_open(FIND_URL)
		return
	told.emit("")
	wait_in(downloads)
	OS.shell_open(FIND_URL)


## Waits for a route file in `folder`; what is there already does not count.
func wait_in(folder: String) -> void:
	_orqwa.watch_downloads(folder)
	_since = Time.get_ticks_msec()
	_label.text = tr(
		"Waiting for a route from Ride with GPS: open it there and paste its link with the Ride with GPS button, or, signed in there, choose Export, then GPX Track, TCX or FIT."
	)
	banner.show()
	_timer.start()


func stop_waiting() -> void:
	_timer.stop()
	banner.hide()
	_orqwa.stop_watching_downloads()


func _on_tick() -> void:
	if Time.get_ticks_msec() - _since > WAIT_LIMIT_MS:
		stop_waiting()
		told.emit(tr("Stopped waiting for a route from Ride with GPS after half an hour."))
		return
	# A dialog idle for a pasted link holds up nothing: an exported route is taken, and closes it.
	if not (can_take.call() or _browser.is_waiting_for_link()):
		return
	var arrived: Dictionary = _orqwa.poll_downloads()
	if arrived.is_empty():
		return
	var path: String = arrived["path"]
	if not arrived["route"]:
		told.emit(
			tr("%s holds no route velo^orbit can read. Still waiting for one.") % path.get_file()
		)
		return
	told.emit("")
	stop_waiting()
	_browser.hide()
	DisplayServer.window_move_to_foreground()
	route_ready.emit(path, OrqwaApp.suggested_course_name(path))


func _on_route_chosen(path: String, route_name: String) -> void:
	stop_waiting()
	route_ready.emit(path, route_name)


func _on_course_wanted(path: String) -> void:
	for course: Dictionary in _orqwa.courses():
		if course.get("path", "") == path:
			course_wanted.emit(course)
			return

extends SceneTree
## Headless checks of installing into the desktop and uninstalling (R343): Velorbit opened from
## its downloaded AppImage offers to install itself, one that was not installed offers no
## uninstall, and the uninstall question keeps the rider's data unless they tick otherwise.
## Run: godot --headless --path app -s res://tests/desktop_install_smoke.gd

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_not_installed()
	await _opened_from_its_app_image()
	await _uninstall_question()
	if not _failed:
		print("DESKTOP INSTALL SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## Run from a build folder or the editor, Velorbit is neither installed nor installable.
func _not_installed() -> void:
	OS.unset_environment("APPIMAGE")
	_check(OrqwaCore.desktop_state() == "unmanaged", "a build folder is not installed")
	_check(not DesktopInstall.can_uninstall(), "nothing to uninstall")
	_check(DesktopInstall.run_command_line() == -1, "no install without --install")
	var about: AboutPage = AboutPage.new()
	root.add_child(about)
	var uninstall: Array[Node] = about.find_children("*", "Button", true, false).filter(
		func(node: Node) -> bool: return (node as Button).text == "Uninstall velo^orbit…"
	)
	_check(uninstall.size() == 1, "About has the uninstall button")
	_check(not uninstall.is_empty() and not (uninstall[0] as Button).visible, "hidden here")
	about.queue_free()


## A downloaded AppImage, not yet in ~/Applications, offers to install, and "Not now" is the
## way out.
func _opened_from_its_app_image() -> void:
	var image: String = OS.get_temp_dir().path_join("Velorbit-0.8.0-linux-x86_64.AppImage")
	var file: FileAccess = FileAccess.open(image, FileAccess.WRITE)
	file.store_buffer("\u007fELF".to_utf8_buffer())
	file.close()
	OS.set_environment("APPIMAGE", image)
	_check(OrqwaCore.desktop_state() == "installable", "a downloaded AppImage is installable")
	var desktop: DesktopInstall = DesktopInstall.new()
	root.add_child(desktop)
	desktop.offer_if_installable()
	await process_frame
	var offer: ConfirmationDialog = _dialog(desktop, "Install velo^orbit")
	_check(offer != null and offer.visible, "it offers to install")
	if offer != null:
		_check(offer.get_ok_button().text == "Install", "Install")
		_check(offer.get_cancel_button().text == "Not now", "Not now")
		offer.hide()
	OS.unset_environment("APPIMAGE")
	DirAccess.remove_absolute(image)
	desktop.queue_free()


## Uninstalling asks first; the rider's rides, courses and settings stay unless ticked.
func _uninstall_question() -> void:
	var desktop: DesktopInstall = DesktopInstall.new()
	root.add_child(desktop)
	desktop.ask_uninstall()
	await process_frame
	var question: ConfirmationDialog = _dialog(desktop, "Uninstall velo^orbit")
	_check(question != null and question.visible, "it asks before uninstalling")
	if question != null:
		var boxes: Array[Node] = question.find_children("*", "CheckBox", true, false)
		_check(boxes.size() == 1, "one choice: the rider's data")
		_check(
			not boxes.is_empty() and not (boxes[0] as CheckBox).button_pressed,
			"the rider's data is kept unless they tick otherwise"
		)
		_check(question.get_ok_button().text == "Uninstall", "Uninstall")
		question.hide()
	desktop.queue_free()


func _dialog(desktop: DesktopInstall, title: String) -> ConfirmationDialog:
	for node: Node in desktop.get_children():
		if node is ConfirmationDialog and (node as ConfirmationDialog).title == title:
			return node as ConfirmationDialog
	return null


func _check(ok: bool, what: String) -> void:
	if not ok:
		_failed = true
		push_error("DESKTOP INSTALL SMOKE TEST FAILED: " + what)

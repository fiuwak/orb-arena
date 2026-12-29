extends SceneTree

# Test through the real viewport. Run with tools/check_game.ps1 (isolated APPDATA).
var tag := OS.get_environment("ORB_CHECK")
func _initialize():
	if tag.is_empty() or not OS.get_environment("APPDATA").replace("\\", "/").contains("/.orb-check/"):
		quit(2)
		return
	run.call_deferred()

func frames(n):
	for i in n:
		await process_frame

func click(x, y, down = true):
	var ev := InputEventMouseButton.new()
	ev.position = Vector2(x, y)
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = down
	root.push_input(ev, true)

func tap(k):
	for pressed in [true, false]:
		var ev := InputEventKey.new()
		ev.keycode = k
		ev.physical_keycode = k
		ev.pressed = pressed
		root.push_input(ev, true)

func press(x,y):
	click(x,y)
	click(x,y,false)
	await frames(4)

func saved():
	var path := OS.get_environment("APPDATA")+"/OrbArena/profile.json"
	if not FileAccess.file_exists(path):
		return {}
	return JSON.parse_string(FileAccess.get_file_as_string(path))

func expect(ok, label):
	if not ok:
		push_error(label)
		quit(3)

func check_controls():
	var cfg = saved().get("weapon",{})
	var camera := root.get_camera_3d()
	if not cfg.is_empty():
		expect(cfg.recoil and cfg.spread and cfg.preset==2 and cfg.strength[2]==105 and cfg.intensity==95, "Saved values on restart")
		tap(KEY_ESCAPE)
		await press(800,450)
		await create_timer(0.08).timeout
		expect(camera.rotation.x > 0.002, "Restored recoil not applied")
		print("PASS: new process loaded saved settings and applied recoil")
		return
	tap(KEY_RIGHT)
	expect(saved().get("weapon",{}).is_empty(),"disabled changes")
	await press(1320,300)
	tap(KEY_LEFT)
	await snap("spread")
	cfg = saved().weapon
	expect(cfg.spread and not cfg.recoil and cfg.intensity==95,"spread only")
	tap(KEY_ESCAPE)
	await press(800,450)
	await create_timer(0.14).timeout
	expect(abs(camera.rotation.x)<0.0001,"spread moved camera")
	tap(KEY_ESCAPE)
	tap(KEY_SPACE)
	tap(KEY_TAB)
	tap(KEY_SPACE)
	for i in 4:
		tap(KEY_RIGHT)
		cfg = saved().weapon
		expect(not cfg.spread and cfg.recoil and cfg.preset==i and cfg.strength[i]==105,"profile %d" % i)
		tap(KEY_ESCAPE)
		await press(800,450)
		await create_timer(0.08).timeout
		expect(camera.rotation.x>0.002,"recoil %d" % i)
		await create_timer(0.10).timeout
		tap(KEY_ESCAPE)
		tap(KEY_DOWN)
	tap(KEY_R)
	expect(saved().weapon.strength[0]==100,"reset")
	await snap("rust-preview")
	tap(KEY_ESCAPE)
	var initial_yaw = camera.rotation.y
	var initial_pitch = camera.rotation.x
	click(800,450)
	await create_timer(0.77).timeout
	click(800,450,false)
	var rise = camera.rotation.x-initial_pitch
	expect(rise > 0.065 and camera.rotation.y < initial_yaw,"standing Rust burst")
	await snap("rust-hud")
	await create_timer(1.4).timeout
	expect(abs(camera.rotation.x-initial_pitch-rise)<0.0001,"Rust view rolled back")
	initial_pitch = camera.rotation.x
	var crouch := InputEventKey.new()
	crouch.keycode = KEY_C
	crouch.physical_keycode = KEY_C
	crouch.pressed = true
	Input.parse_input_event(crouch)
	await create_timer(0.55).timeout
	expect(camera.position.y < 1.1, "crouch camera")
	click(800,450)
	await create_timer(0.77).timeout
	click(800,450,false)
	expect(camera.rotation.x-initial_pitch > 0.025 and camera.rotation.x-initial_pitch < rise*0.78,"crouched Rust burst")
	print("PASS: Rust burst rise standing=",rad_to_deg(rise)," crouched=",rad_to_deg(camera.rotation.x-initial_pitch))
	crouch.pressed = false
	Input.parse_input_event(crouch)
	tap(KEY_ESCAPE)
	await frames(3)
	await press(980,448)
	await snap("recoil")
	tap(KEY_TAB)
	tap(KEY_SPACE)
	cfg = saved().weapon
	expect(cfg.spread and cfg.recoil and cfg.preset==2 and cfg.strength[2]==105,"both")
	tap(KEY_ESCAPE)
	click(800,450)
	await create_timer(1.0).timeout
	expect(camera.rotation.x>0.04,"auto fire")
	click(800,450,false)
	await frames(2)
	var held_view = camera.rotation
	var motion := InputEventMouseMotion.new()
	motion.relative = Vector2(30,18)
	motion.screen_relative = motion.relative
	root.push_input(motion,true)
	await frames(2)
	var view = camera.rotation
	expect(view.distance_to(held_view)>0.005,"mouse movement ignored")
	await create_timer(1.7).timeout
	expect(camera.rotation.distance_to(view)<0.0001,"camera rollback")
	tap(KEY_ESCAPE)
	await frames(3)
	await press(320,659)
	await create_timer(1.6).timeout
	expect(abs(camera.rotation.x)<0.0001 and Input.mouse_mode==Input.MOUSE_MODE_CAPTURED,"restart match")
	print("PASS: pause, toggles, keyboard, mouse, 4 profiles, burst, no rollback, restart")

func check_maps():
	var counts := []
	for cycle in 3:
		for i in 6:
			await press(175+i*242,710)
			expect(saved().get("map",-1)==i,"map %d" % i)
		await frames(5)
		counts.append(get_node_count())
	print("Map-switch nodes=",counts," orphans=",Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	expect(counts[0]==counts[2],"map node growth")
	await press(175,710)
	for mode in [[250,215],[700,215],[250,410],[700,410],[240,580]]:
		await press(mode[0],mode[1])
		tap(KEY_ENTER)
		await create_timer(1.6).timeout
		expect(Input.mouse_mode==Input.MOUSE_MODE_CAPTURED,"solo entry")
		await press(800,450)
		tap(KEY_ESCAPE)
		await frames(4)
		await press(650,659)
		if mode[1]==580:
			expect(saved().records.size()>=1 and saved().records[0].mode=="unlimited","endless finish")
			tap(KEY_ESCAPE)
			await frames(4)
		await press(200,275)
	print("PASS: map switches and solo modes")

func peer_send(peer, msg):
	peer.put_data((JSON.stringify(msg)+"\n").to_utf8_buffer())

var partial := ""
func receive(peer, kind, timeout):
	var until := Time.get_ticks_msec()+int(timeout*1000)
	while Time.get_ticks_msec()<until:
		peer.poll()
		if peer.get_available_bytes():
			partial += peer.get_utf8_string(peer.get_available_bytes())
		while partial.contains("\n"):
			var start = partial.find("\n")
			var msg = JSON.parse_string(partial.left(start))
			partial = partial.substr(start+1)
			if msg.t==kind:
				return msg
		await process_frame
	expect(false,"timeout: "+kind)
	return {}

func check_network():
	expect(OS.get_environment("ORB_LOOPBACK_ONLY")=="1","require local binding")
	await press(200,340)
	await press(200,295)
	for i in 5: tap(KEY_BACKSPACE)
	var port := 49160+OS.get_process_id()%10000
	for ch in str(port):
		var ev := InputEventKey.new()
		ev.unicode = ch.unicode_at(0)
		ev.keycode = ev.unicode
		ev.pressed = true
		root.push_input(ev,true)
	tap(KEY_ENTER)
	await press(300,770)
	var peer := StreamPeerTCP.new()
	expect(peer.connect_to_host("127.0.0.1",port)==OK,"connect")
	await create_timer(0.1).timeout
	peer.poll()
	expect(peer.get_status()==StreamPeerTCP.STATUS_CONNECTED,"loopback host")
	peer_send(peer,{"t":"hello","name":"Guest","protocol":5})
	var welcome = await receive(peer,"welcome",1.0)
	expect(welcome.id==1 and welcome.protocol==5,"version")
	peer_send(peer,{"t":"ready","ready":true})
	await create_timer(0.18).timeout
	await press(1390,840)
	var start = await receive(peer,"start",4.0)
	expect(start.players.size()==2,"roster")
	var initial = await receive(peer,"snapshot",2.5)
	var me = initial.players[0]
	# Fire at host from a short clear lane on the default arena.
	peer_send(peer,{"t":"state","x":me.x,"y":0,"z":me.z+2.0,"yaw":0,"pitch":0,"crouch":false})
	peer_send(peer,{"t":"fire","dir":[0,-0.28,-0.96]})
	var hit = await receive(peer,"hit",1.0)
	expect(hit.by==1 and hit.target==0 and hit.hp==80 and hit.part==0,"host damage")
	tap(KEY_ESCAPE)
	tap(KEY_SPACE)
	tap(KEY_TAB)
	tap(KEY_SPACE)
	tap(KEY_ESCAPE)
	click(800,450)
	await create_timer(0.42).timeout
	click(800,450,false)
	partial = ""
	peer.poll()
	if peer.get_available_bytes(): peer.get_data(peer.get_available_bytes())
	var stats = await receive(peer,"snapshot",1.0)
	expect(stats.players[0].shots>=3,"replicated shot count")
	peer.disconnect_from_host()
	await create_timer(0.18).timeout
	print("PASS: local PvP lobby, ready, match start, host-confirmed damage, return fire and disconnect")

func drill_ui():
	await press(270,202)
	await snap("catalog")
	if not saved().get("hall",{}).get("slots",[]).is_empty():
		await press(824,136)
		await press(160,249)
		await snap("saved")
		expect(saved().hall.slots[0][0].count==64,"load after restart")
		print("PASS: hall preset after process restart")
		return
	await press(373,137)
	await press(491,393)
	await press(1210,132)
	for i in 6:
		await press(1024+(i%3)*177,350+floor(i/3.0)*44)
	await snap("theme")
	await press(1020,136)
	for i in 60:
		await press(1460,355)
	await press(1010,779)
	var data = saved().hall
	expect(data.selected.kind==13 and data.selected.count==64 and data.style.theme==5,"chaos and theme selection")
	await press(1340,783)
	await create_timer(3.35).timeout
	await snap("load")
	var t = Time.get_ticks_usec()
	var intervals = []
	var calls := 0.0
	click(800,450)
	for i in 600:
		await process_frame
		var next = Time.get_ticks_usec()
		intervals.append((next-t)*0.001)
		t=next
		calls += Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)
	click(800,450,false)
	intervals.sort()
	print("64 targets 600 frames, median ms=",intervals[300]," p95=",intervals[570]," calls=",calls/600," nodes=",get_node_count())
	tap(KEY_ESCAPE)
	await frames(4)
	await press(800,516)
	await snap("report")
	tap(KEY_ESCAPE)
	await frames(4)
	await press(610,136)
	await snap("challenges")
	await press(1340,783)
	await snap("countdown")
	await create_timer(3.2).timeout
	await snap("speed")
	expect(Input.mouse_mode==Input.MOUSE_MODE_CAPTURED,"speed round started")
	print("PASS: hall launch, tabs, themes, preset, 64 active targets, results and speed challenge")

func check_duel():
	await press(245,210)
	await press(604,136)
	await press(472,265)
	await press(1300,777)
	var peer := StreamPeerTCP.new()
	expect(peer.connect_to_host("127.0.0.1",25565)==OK,"duel connect")
	await create_timer(0.1).timeout
	peer.poll()
	expect(peer.get_status()==StreamPeerTCP.STATUS_CONNECTED,"duel ready")
	peer_send(peer,{"t":"hello","name":"Guest","protocol":5})
	var lobby = await receive(peer,"lobby",1.0)
	expect(lobby.duel and lobby.players.size()==2,"duel lobby")
	peer_send(peer,{"t":"ready","ready":true})
	await create_timer(0.18).timeout
	await press(1390,840)
	var start = await receive(peer,"duel_start",4.0)
	expect(start.has("seed"),"shared seed")
	await create_timer(4.45).timeout
	await snap("duel")
	await press(800,450)
	var done = await receive(peer,"duel_done",26.0)
	expect(done.score.elapsed_ms==25000,"duel time")
	peer_send(peer,{"t":"duel_done","score":{"points":620,"hits":1,"misses":9,"elapsed_ms":25000,"best_chain":1,"reaction_ms":690,"cleared":false}})
	await create_timer(0.18).timeout
	await snap("duel-report")
	print("PASS: local reaction duel, synchronized seed, timed finish, results exchanged")
	peer.disconnect_from_host()

func physical(k, down):
	var ev := InputEventKey.new()
	ev.keycode=k
	ev.physical_keycode=k
	ev.pressed=down
	Input.parse_input_event(ev)

func aim_at(point,zoom=1.0):
	var cam = root.get_camera_3d()
	var dir = (point-cam.global_position).normalized()
	var yaw = atan2(-dir.x,-dir.z)
	var pitch = asin(dir.y)
	var cfg = saved()
	var per_count = deg_to_rad(360.0*2.54/(cfg.cm360*cfg.dpi))
	var ev := InputEventMouseMotion.new()
	ev.relative = Vector2(wrapf(cam.rotation.y-yaw,-PI,PI),cam.rotation.x-pitch)*zoom/per_count
	ev.screen_relative=ev.relative
	root.push_input(ev,true)
	await frames(2)

func ads(held):
	var ev := InputEventMouseButton.new()
	ev.button_index=MOUSE_BUTTON_RIGHT
	ev.pressed=held
	root.push_input(ev,true)

func check_zoom():
	var cam=root.get_camera_3d()
	var initial=cam.fov
	var view=cam.rotation
	ads(true)
	await create_timer(0.24).timeout
	var ratio=tan(deg_to_rad(initial/2.))/tan(deg_to_rad(cam.fov/2.))
	expect(abs(ratio-1.6)<0.001 and cam.rotation.distance_to(view)<0.0001,"ADS optical zoom")
	ads(false)
	await create_timer(0.24).timeout
	expect(abs(cam.fov-initial)<0.001 and cam.rotation.distance_to(view)<0.0001,"ADS release changed aim")

func check_orbit():
	await press(270,202)
	await press(624,231)
	await press(1410,611) # untimed
	await press(881,283)
	await create_timer(3.12).timeout
	var cam=root.get_camera_3d()
	var hall=root.find_child("AimHall3D",true,false)
	expect(hall!=null and saved().hall.selected.kind==19 and saved().hall.selected.seconds==0,"orbit selection")
	var target=hall.get_node("Target00")
	expect(target.visible and not hall.get_node("Target01").visible,"single orb")
	await check_zoom()
	var initial=cam.fov
	ads(true)
	await create_timer(0.22).timeout
	await aim_at(target.global_position,1.6)
	click(800,450)
	var start=Time.get_ticks_msec()
	var behind=false
	var last=target.global_position-cam.global_position
	var signs=Vector3.ZERO
	var turns=Vector3.ZERO
	while Time.get_ticks_msec()-start<10500:
		await aim_at(target.global_position,1.6)
		var pos=target.global_position-cam.global_position
		behind=behind or pos.z>7.
		var a=Vector2(last.x,last.z)
		var b=Vector2(pos.x,pos.z)
		var changes=Vector3(a.angle_to(b)*10.,pos.y-last.y,b.length()-a.length())
		for axis in 3:
			if abs(changes[axis])>0.0001:
				if changes[axis]*signs[axis]<0.: turns[axis]+=1.
				signs[axis]=sign(changes[axis])
		last=pos
		expect(target.visible,"target disappeared")
	click(800,450,false)
	expect(behind,"orb never passed behind spawn")
	expect(turns.x>=8 and turns.y>=8 and turns.z>=8,"too few turns "+str(turns))
	print("PASS: orbit direction changes (angular, vertical, radial): ",turns)
	tap(KEY_ESCAPE)
	await frames(4)
	ads(false)
	await press(800,382)
	await frames(6)
	expect(abs(cam.fov-initial)<0.001,"ADS stuck after pause")
	tap(KEY_ESCAPE)
	await frames(4)
	await press(800,515)
	var rec=saved().hall.history[0].recent[-1]
	expect(rec.hits>=70 and rec.points>rec.hits*10,"tracking points + hold bonus")
	print("PASS: orbit, ADS, continuous fire, 360 turn, pause reset and saved score: ",rec)
	tap(KEY_ESCAPE)
	await frames(4)
	tap(KEY_ESCAPE)
	await frames(4)
	await press(200,275)
	await press(700,581)
	tap(KEY_ENTER)
	await create_timer(2.2).timeout
	expect(root.find_child("AimHall3D",true,false)==null and Input.mouse_mode==Input.MOUSE_MODE_CAPTURED,"orbit leaked into solo")
	await check_zoom()
	print("PASS: classic solo ADS and release")

func check_card_spacing():
	await press(270,202)
	for category in 3:
		await press(180+category*216,137)
		await RenderingServer.frame_post_draw
		var img=root.get_texture().get_image()
		var ui_size=root.get_node("OrbArena").size
		var scale=img.get_height()/ui_size.y
		var sx=img.get_width()/ui_size.x
		print("Hall raster: ",img.get_size()," UI: ",ui_size)
		var compact=category==0
		for idx in [10,8,2][category]:
			var cols=2 if compact else 3
			var left=(ui_size.x-1440.)*0.5+(idx%cols)*(432 if compact else 289)
			var top=(179 if compact else 183)+floor(idx/float(cols))*(139 if compact else 185)
			# Inspect the actual rasterized text. There must be a clear row
			# between heading and description, and before the record band.
			for band in ([[47,55],[85,89]] if compact else [[59,71],[120,132]]):
				var clear=false
				for y in range(ceil((top+band[0])*scale),floor((top+band[1])*scale)):
					var occupied=false
					for x in range(ceil((left+16)*sx),floor((left+(404 if compact else 258))*sx)):
						if img.get_pixel(x,y).g>0.34:
							occupied=true
							break
					if not occupied:
						clear=true
						break
				expect(clear,"text collision at %s / %s / %s"%[category,idx,band])
	print("PASS: rendered spacing in 20 hall cards at ",root.get_texture().get_size())

func check_3d():
	await press(270,202)
	var counts=[]
	for mode in 18:
		var cat = 0 if mode<9 else (1 if mode<17 else 2)
		var idx = mode if cat==0 else (mode-9 if cat==1 else 0)
		await press(180+cat*216,137)
		if cat==0:
			if idx>0: idx+=1
			await press(210+(idx%2)*432,225+floor(idx/2.0)*139)
		else:
			await press(210+(idx%3)*289,230+floor(idx/3.0)*185)
		# Six materials, all three arenas, all eighteen solo scenarios.
		await press(1210,132)
		await press(1024+(mode%3)*177,350+floor((mode%6)/3.0)*44)
		await press(1020,136)
		await press(1310,779)
		await create_timer(3.12).timeout
		var hall = root.find_child("AimHall3D",true,false)
		expect(hall!=null,"missing 3D world "+str(mode))
		var cam = root.get_camera_3d()
		if mode==1:
			var target = hall.get_node("Target00")
			await aim_at(target.global_position)
			var dir = -cam.global_basis.z
			expect(dir.dot((target.global_position-cam.global_position).normalized())>0.99999,"center-ray calibration")
			await press(800,450)
			expect(not target.visible,"3D clicking failed")
			var origin=cam.position
			physical(KEY_W,true)
			await create_timer(0.25).timeout
			physical(KEY_W,false)
			expect(cam.position.distance_to(origin)>1.,"WASD not moving")
			physical(KEY_C,true)
			await create_timer(0.4).timeout
			expect(cam.position.y<1.12,"3D crouch")
			physical(KEY_C,false)
			await create_timer(0.4).timeout
			physical(KEY_SPACE,true)
			await create_timer(0.12).timeout
			physical(KEY_SPACE,false)
			expect(cam.position.y>1.9,"3D jump")
			await create_timer(0.8).timeout
			var ev := InputEventMouseMotion.new()
			ev.relative=Vector2(300,0);ev.screen_relative=ev.relative
			var last=cam.rotation.y
			root.push_input(ev,true)
			await frames(3)
			expect(abs(cam.rotation.y-last)>0.1,"camera turn")
		if mode in [0,2,3,7,10,11,15,17]:
			await snap("3d-"+str(mode))
		tap(KEY_ESCAPE)
		await frames(3)
		await press(800,580)
		await frames(5)
		expect(root.find_child("AimHall3D",true,false)==null,"world not released")
		counts.append(get_node_count())
	expect(counts.max()-counts.min()<=2,"scene count grew "+str(counts))
	print("PASS: 18 solo 3D scenarios, 6 themes, exact center-ray hit, movement, crouch, jump, scene cleanup ",counts)

func close_game():
	root.propagate_notification(Node.NOTIFICATION_WM_CLOSE_REQUEST)
	await create_timer(1.0).timeout
	expect(false,"close timed out")

func snap(label):
	await frames(4)
	var img := root.get_texture().get_image()
	img.resize(1120,630,Image.INTERPOLATE_LANCZOS)
	img.save_png("res://.orb-check/" + tag + "-" + label + ".png")

func run():
	root.add_child(load("res://main.tscn").instantiate())
	await frames(20)
	if tag.begins_with("layout"):
		await check_card_spacing()
		await close_game()
		return
	if tag.begins_with("orbit"):
		await check_orbit()
		await close_game()
		return
	if tag.begins_with("portable"):
		await press(270,202)
		await press(210,361)
		await press(1310,779)
		await create_timer(3.2).timeout
		var hall=root.find_child("AimHall3D",true,false)
		expect(hall!=null,"portable 3D range")
		var target=hall.get_node("Target00")
		await aim_at(target.global_position)
		await press(800,450)
		expect(not target.visible,"portable 3D hit")
		print("PASS: standalone Windows build, 3D scene, mouse aiming, ray hit")
		await close_game()
		return
	if tag.begins_with("three"):
		await check_3d()
		await close_game()
		return
	if tag.begins_with("hall"):
		await drill_ui()
		await close_game()
		return
	if tag.begins_with("duel"):
		await check_duel()
		await close_game()
		return
	if tag.begins_with("pvp"):
		await check_network()
		await close_game()
		return
	click(200, 275)
	click(200, 275, false)
	await frames(5)
	if tag.begins_with("maps"):
		await check_maps()
		await close_game()
		return
	tap(KEY_ENTER)
	await create_timer(2.1).timeout
	await snap("solo")
	var fixed := Camera3D.new()
	root.add_child(fixed)
	fixed.position = Vector3(0, 7, 26)
	fixed.look_at(Vector3(0, 1, 0))
	fixed.fov = 80
	fixed.make_current()
	await frames(60)
	var times: Array[int] = []
	var start := Time.get_ticks_usec()
	var prev := start
	var calls := 0.0
	for i in 360:
		await process_frame
		var now := Time.get_ticks_usec()
		times.append(now-prev)
		prev = now
		calls += Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)
	times.sort()
	print(tag, " frames=", times.size(), " ms median=", times[180]/1000.0, " p95=", times[342]/1000.0, " calls=", calls/360, " nodes=",get_node_count(), " memory=",OS.get_static_memory_usage())
	await snap("fixed")
	fixed.queue_free()
	await frames(3)
	tap(KEY_ESCAPE)
	await snap("pause")
	if tag.begins_with("qa"):
		await check_controls()
	await close_game()

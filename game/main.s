; SPDX-License-Identifier: Apache-2.0
;
; The main loop of Oluja: input, the hero, the camera, the lightning, and
; the drawing, once a frame.

	.module main
	.hd64
	.include "world.inc"

	.globl	_main
	.globl	_tile_gfx
	.globl	_start_x
	.globl	_start_y

	.globl	gfx_base
	.globl	cam_x
	.globl	cam_bx
	.globl	cam_y
	.globl	torch_level
	.globl	frame
	.globl	keys
	.globl	quit
	.globl	back_off
	.globl	back_apply

	.globl	render_init
	.globl	make_dim_pages
	.globl	render_window
	.globl	win_cc
	.globl	win_cr
	.globl	mods_clear
	.globl	input_init
	.globl	sound_init
	.globl	input_read
	.globl	hero_init
	.globl	hero_update
	.globl	hero_x
	.globl	hero_y
	.globl	sprites_init
	.globl	flash_init
	.globl	flash_update
	.globl	flash_on
	.globl	hud_init
	.globl	hud_update
	.globl	screen_clear
	.globl	help_show
	.globl	help_want
	.globl	span_clear
	.globl	rand
	.globl	rand_seed
	.globl	minutes
	.globl	frame_wait
	.globl	rooms_init
	.globl	rooms_update
	.globl	won
	.globl	glow_reset
	.globl	glow_move
	.globl	glow_paint
	.globl	map_show
	.globl	map_want
	.globl	end_show
	.globl	death_show
	.globl	deaths
	.globl	hero_dead
	.globl	hero_revive
	.globl	actors_init
	.globl	actors_sleep
	.globl	actors_update
	.globl	strike_update

VIEW_W = 512			; pixels across
VIEW_H = 232			; rows above the status line
; The hero stays between these screen columns. Both are 2 past a byte: so
; the light stands still on the screen when the camera goes along.
DEAD_L = 202
DEAD_R = 302
DEAD_T = 84			; and these screen rows
DEAD_B = 140

	.area	_DATA
gfx_base:	.ds	2		; the tile pictures, on a 256-byte boundary
cam_x:		.ds	2		; world pixel at the left of the screen (a multiple of 4)
cam_bx:		.ds	2		; cam_x / 4
cam_y:		.ds	2		; world row at the top of the screen
torch_level:	.ds	1
frame:		.ds	2
keys:		.ds	1
quit:		.ds	1
rand_seed:	.ds	2
minutes:	.ds	1		; of play
deaths:		.ds	1
min_frames:	.ds	2		; frames of this minute

	.area	_BUFFERS
gfx_ram:	.ds	3 * 4 * 512 + 256	; full, dim and outer ring sets

	.area	_CODE

_main:
	; The tile pictures, on a page boundary: a row offset in a picture
	; then never carries into the high byte.
	ld	hl,#gfx_ram + 255
	ld	l,#0
	ld	(gfx_base),hl
	ex	de,hl
	ld	hl,#_tile_gfx
	ld	bc,#4 * 512
	ldir
	call	make_dim_pages
	ld	hl,#0x5a17
	ld	(rand_seed),hl
	call	screen_clear
	call	input_init
	call	sound_init
	call	render_init
	call	sprites_init
new_game:
	call	mods_clear
	call	rooms_init
	call	hero_init
	call	actors_init
	ld	hl,#0
	ld	(min_frames),hl
	ld	a,l
	ld	(minutes),a
	ld	(deaths),a
	ld	a,#TORCH_LEVELS - 1
	ld	(torch_level),a
	call	camera_jump
	call	flash_init
	call	help_show
	call	show_again
	call	frame_init

loop:
	call	input_read
	ld	a,(quit)
	or	a
	jr	nz,done
	ld	a,(help_want)
	or	a
	call	nz,help_again
	ld	a,(map_want)
	or	a
	call	nz,map_again
	call	strike_update
	call	hero_update
	call	rooms_update
	ld	a,(won)
	or	a
	jr	nz,the_end
	call	actors_update
	ld	a,(hero_dead)
	or	a
	call	nz,death
	call	camera_follow
	call	glow_move		; before a flash covers the screen
	call	flash_update
	call	window_place
	call	render_window
	call	glow_paint
	call	hud_update
	call	frame_wait
	call	clock
	ld	hl,(frame)
	inc	hl
	ld	(frame),hl
	jr	loop

; The hero has no heart left: it wakes where it took the last stone.
death:
	ld	hl,#deaths
	inc	(hl)
	jr	nz,1$
	dec	(hl)			; 255 at most
1$:	call	death_show
	call	hero_revive
	call	actors_sleep
	call	camera_jump
	call	flash_init
	jp	show_again

the_end:
	call	end_show
	jp	new_game

done:
	call	screen_clear
	ret

; Shows the help, then draws the game anew.
help_again:
	xor	a
	ld	(help_want),a
	call	help_show
	; fall through

; Draws the game on a screen that was cleared.
show_again:
	call	hud_init
	call	glow_reset
	jp	span_clear

; Shows the map, then draws the game anew.
map_again:
	xor	a
	ld	(map_want),a
	call	map_show
	jr	show_again

; Counts the minutes of play.
clock:
	ld	hl,(min_frames)
	inc	hl
	ld	(min_frames),hl
	ld	de,#60 * 25
	or	a
	sbc	hl,de
	ret	c
	ld	(min_frames),hl		; 0
	ld	hl,#minutes
	inc	(hl)
	ret	nz
	dec	(hl)			; 255 at most
	ret

; The game runs at 25 frames a second: timer 1 of the HD64180 (PRT1)
; counts down at the clock / 20 and sets its flag every 40 ms. The
; interrupt of the timer stays off, and timer 0 is left as it is.
PRT_TICKS = 6144000 / 20 / 25	; ticks in a game frame
TCR = 0x10			; timer control: bit 1 runs timer 1, bit 7 its flag
TMDR1L = 0x14			; timer 1 count
TMDR1H = 0x15
RLDR1L = 0x16			; timer 1 reload
RLDR1H = 0x17

frame_init:
	ld	a,#<(PRT_TICKS - 1)
	out0	(RLDR1L),a
	out0	(TMDR1L),a
	ld	a,#>(PRT_TICKS - 1)
	out0	(RLDR1H),a
	out0	(TMDR1H),a
	in0	a,(TCR)
	and	#0x3f
	and	#~0x20			; no interrupt from timer 1
	or	#0x02
	out0	(TCR),a
	ret

; Waits for the end of the 40 ms of this frame. A frame that took longer
; goes on at once.
frame_wait:
	in0	a,(TCR)
	bit	7,a
	jr	z,frame_wait
	in0	a,(TMDR1L)		; reading the count after TCR clears the flag
	ret

; Shows or hides the faint back wall in lit open air: the picture of open
; air in every theme is copied from the data, or made black.
back_apply:
	ld	hl,(gfx_base)
	ld	de,#_tile_gfx
	ld	c,#4			; themes
1$:	ld	b,#16
	push	hl
	push	de
2$:	ld	a,(back_off)
	or	a
	ld	a,(de)
	jr	z,3$
	xor	a
3$:	ld	(hl),a
	inc	hl
	inc	de
	djnz	2$
	pop	de
	pop	hl
	push	bc
	ld	bc,#512
	add	hl,bc
	ex	de,hl
	add	hl,bc
	ex	de,hl
	pop	bc
	dec	c
	jr	nz,1$
	jp	make_dim_pages

; Puts the camera so that the hero is in the middle of the screen.
camera_jump:
	ld	hl,(hero_x)
	ld	de,#VIEW_W / 2
	call	sub_clamp
	ld	(cam_x),hl
	ld	hl,(hero_y)
	ld	de,#VIEW_H / 2
	call	sub_clamp
	ld	(cam_y),hl
	jp	camera_limit

; HL = HL - DE, or 0 when that is negative.
sub_clamp:
	or	a
	sbc	hl,de
	ret	nc
	ld	hl,#0
	ret

; Keeps the hero inside the dead zone of the screen. The camera holds
; still while a lightning picture is on the screen.
camera_follow:
	ld	a,(flash_on)
	or	a
	ret	nz
	; Across: screen x = hero_x - cam_x.
	ld	hl,(hero_x)
	ld	de,(cam_x)
	or	a
	sbc	hl,de
	ld	de,#DEAD_L
	or	a
	sbc	hl,de
	jr	nc,1$
	; Left of the zone by -HL pixels: move the camera left.
	ld	de,(cam_x)
	add	hl,de
	bit	7,h
	jr	z,2$
	ld	hl,#0
	jr	2$
1$:	ld	de,#DEAD_R - DEAD_L
	or	a
	sbc	hl,de
	jr	c,3$
	ld	de,(cam_x)
	add	hl,de
2$:	ld	a,l
	and	#0xfc
	ld	l,a
	ld	(cam_x),hl
3$:	; Down: screen y = hero_y - cam_y.
	ld	hl,(hero_y)
	ld	de,(cam_y)
	or	a
	sbc	hl,de
	ld	de,#DEAD_T
	or	a
	sbc	hl,de
	jr	nc,4$
	ld	de,(cam_y)
	add	hl,de
	bit	7,h
	jr	z,5$
	ld	hl,#0
	jr	5$
4$:	ld	de,#DEAD_B - DEAD_T
	or	a
	sbc	hl,de
	jr	c,camera_limit
	ld	de,(cam_y)
	add	hl,de
5$:	ld	(cam_y),hl
	; fall through

; Keeps the camera inside the world, and works out cam_bx.
camera_limit:
	ld	hl,(cam_x)
	ld	de,#WORLD_W * 8 - VIEW_W
	call	min_hl_de
	ld	a,l
	and	#0xfc
	ld	l,a
	ld	(cam_x),hl
	srl	h
	rr	l
	srl	h
	rr	l
	ld	(cam_bx),hl
	ld	hl,(cam_y)
	ld	de,#WORLD_H * 8 - VIEW_H
	call	min_hl_de
	ld	(cam_y),hl
	ret

; HL = min(HL, DE), unsigned.
min_hl_de:
	push	hl
	or	a
	sbc	hl,de
	pop	hl
	ret	c
	ex	de,hl
	ret

; Puts the light around the hero: its middle on the screen.
window_place:
	ld	hl,(hero_x)
	ld	de,#2
	add	hl,de			; the middle of the hero
	ld	de,(cam_x)
	or	a
	sbc	hl,de
	srl	h
	rr	l
	srl	h
	rr	l
	ld	a,l
	ld	(win_cc),a
	ld	hl,(hero_y)
	ld	de,#3
	add	hl,de
	ld	de,(cam_y)
	or	a
	sbc	hl,de
	ld	a,h
	or	a
	ld	a,l
	jr	z,1$
	ld	a,#255
1$:	ld	(win_cr),a
	ret

; A random byte in A, from a 16-bit xorshift. Keeps BC, DE.
rand:
	push	hl
	ld	hl,(rand_seed)
	ld	a,h
	rra
	ld	a,l
	rra
	xor	h
	ld	h,a
	ld	a,l
	rra
	ld	a,h
	rra
	xor	l
	ld	l,a
	xor	h
	ld	h,a
	ld	(rand_seed),hl
	pop	hl
	ret

; Writes black over the whole screen.
screen_clear:
	xor	a
	ld	c,#0
1$:	ld	b,#0x80
2$:	out	(c),a
	inc	b
	jr	nz,2$
	inc	c
	jr	nz,1$
	ret

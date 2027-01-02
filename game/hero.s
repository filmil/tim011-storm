; SPDX-License-Identifier: Apache-2.0
;
; The hero: walking, jumping, falling, climbing.
;
; The hero is 4 pixels wide and 8 rows high; hero_x and hero_y are its top
; left corner in world pixels. Speeds are in sixteenths of a pixel.

	.module hero
	.hd64
	.include "world.inc"

	.globl	_start_x
	.globl	_start_y
	.globl	keys
	.globl	frame
	.globl	tile_flags_at

	.globl	hero_init
	.globl	hero_update
	.globl	hero_x
	.globl	hero_y
	.globl	hero_dir
	.globl	hero_sprite
	.globl	hero_state
	.globl	hero_hp
	.globl	hero_hurt
	.globl	px_flags
	.globl	hero_hit
	.globl	hero_revive
	.globl	hero_dead
	.globl	strike
	.globl	STRIKE_OUT
	.globl	redraw
	.globl	room_here
	.globl	sound_ouch

K_LEFT = 0x01
K_RIGHT = 0x02
K_UP = 0x04
K_DOWN = 0x08
K_JUMP = 0x10
K_FIRE = 0x20

GRAVITY = 6
JUMP_V = 62			; 18 pixels up: over a block two tiles high
MAX_FALL = 64

ST_GROUND = 0
ST_AIR = 1
ST_CLIMB = 2

	.area	_DATA
hero_x:		.ds	2
hero_y:		.ds	2
hero_vy:	.ds	1		; signed, down is positive
hero_sub:	.ds	1		; the fraction of a pixel moved so far
hero_dir:	.ds	1		; 0 right, 1 left
hero_state:	.ds	1
hero_walk:	.ds	1		; counts the steps, for the pictures
hero_sprite:	.ds	1
hero_hp:	.ds	1
hero_hurt:	.ds	1		; frames of blinking after a hit
jump_latch:	.ds	1		; set until the jump key goes up
moved:		.ds	1
hero_dead:	.ds	1		; set when the last heart is gone
safe_x:		.ds	2		; where the hero wakes after a death
safe_y:		.ds	2
air_dx:		.ds	1		; the keys left or right held when the feet left the ground

	.area	_CODE

hero_init:
	ld	hl,(_start_x)
	add	hl,hl
	add	hl,hl
	add	hl,hl
	inc	hl
	inc	hl
	ld	(safe_x),hl
	ld	hl,(_start_y)
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ld	(safe_y),hl
	; fall through

; Puts the hero, well again, where it took the last stone, or at the start.
hero_revive:
	ld	hl,(safe_x)
	ld	(hero_x),hl
	ld	hl,(safe_y)
	ld	(hero_y),hl
	ld	a,#HP_FULL
	ld	(hero_hp),a
	ld	a,#ST_AIR
	ld	(hero_state),a
	xor	a
	ld	(hero_vy),a
	ld	(hero_sub),a
	ld	(hero_dir),a
	ld	(hero_hurt),a
	ld	(jump_latch),a
	ld	(air_dx),a
	ld	(hero_dead),a
	ret

; The hero takes a stone here: its hearts are full again, and it wakes here
; after a death.
	.globl	hero_safe
hero_safe:
	ld	hl,(hero_x)
	ld	(safe_x),hl
	ld	hl,(hero_y)
	ld	(safe_y),hl
	ld	a,#HP_FULL
	ld	(hero_hp),a
	ret

; Something hurts the hero: a heart less and a hop, and then nothing can
; hurt it for a while. Keeps IX.
HURT = 45
hero_hit:
	ld	a,(hero_hurt)
	or	a
	ret	nz
	ld	a,#HURT
	ld	(hero_hurt),a
	ld	a,#1
	ld	(redraw),a
	call	sound_ouch
	ld	a,(hero_state)
	cp	#ST_CLIMB
	jr	z,1$			; it holds on to the ladder
	ld	a,#ST_AIR
	ld	(hero_state),a
	ld	a,#-36
	ld	(hero_vy),a
1$:	ld	hl,#hero_hp
	dec	(hl)
	ret	nz
	ld	a,#1
	ld	(hero_dead),a
	ret

; Spikes, thorns and the like hurt at the feet of the hero and at its head.
hazards:
	ld	hl,(hero_x)
	inc	hl
	inc	hl
	ld	de,(hero_y)
	inc	de
	call	px_flags
	and	#TF_HURTS
	jr	nz,hero_hit
	ld	hl,(hero_y)
	ld	de,#6
	add	hl,de
	ex	de,hl
	ld	hl,(hero_x)
	inc	hl
	inc	hl
	call	px_flags
	and	#TF_HURTS
	ret	z
	jr	hero_hit

; The flags of the tile under world pixel HL, DE in A (the kind in C).
; Keeps HL and DE.
px_flags:
	push	hl
	push	de
	srl	h
	rr	l
	srl	h
	rr	l
	srl	h
	rr	l
	ex	de,hl
	srl	h
	rr	l
	srl	h
	rr	l
	srl	h
	rr	l
	ex	de,hl
	call	tile_flags_at
	pop	de
	pop	hl
	ret

; Z clear when a solid tile lies anywhere in the column of pixels at x = HL
; from row DE to row DE + 7 (the height of the hero).
column_solid:
	call	px_flags
	and	#TF_SOLID
	ret	nz
	push	de
	ld	a,e
	add	a,#7
	ld	e,a
	jr	nc,1$
	inc	d
1$:	call	px_flags
	pop	de
	and	#TF_SOLID
	ret

; Z clear when a solid tile lies in the row of pixels at y = DE from column
; HL to column HL + 3.
row_solid:
	call	px_flags
	and	#TF_SOLID
	ret	nz
	push	hl
	inc	hl
	inc	hl
	inc	hl
	call	px_flags
	pop	hl
	and	#TF_SOLID
	ret

; Z clear when the hero, with its top left at HL, DE, would stand on
; something: a solid tile, a platform or the top of a ladder, just under
; its feet, when the feet are on the top row of that tile.
standing_at:
	push	de
	ld	a,e
	add	a,#8
	ld	e,a
	jr	nc,1$
	inc	d
1$:	ld	a,e
	and	#7
	jr	nz,st_solid_only	; the feet are inside a tile row
	call	st_foot
	jr	nz,st_out
	push	hl
	inc	hl
	inc	hl
	inc	hl
	call	st_foot
	pop	hl
st_out:
	pop	de
	ret
st_solid_only:
	pop	de
	xor	a
	ret
; One foot at HL, DE: solid or platform, or a ladder with no ladder above.
st_foot:
	call	px_flags
	ld	b,a
	and	#TF_SOLID | TF_PLAT
	ret	nz
	ld	a,b
	and	#TF_CLIMB
	ret	z
	ld	a,(keys)
	and	#K_DOWN
	jr	nz,2$			; going down the ladder
	ld	a,(hero_state)
	cp	#ST_GROUND
	jr	z,3$			; walking over a ladder: it is floor
	push	de
	ld	a,e
	sub	#8
	ld	e,a
	jr	nc,1$
	dec	d
1$:	call	px_flags
	pop	de
	and	#TF_CLIMB
	jr	nz,2$
3$:	or	#1
	ret
2$:	xor	a
	ret

; Z clear when there is something to climb at the middle of the hero, at
; row DE + A.
climb_at:
	push	hl
	push	de
	inc	hl
	inc	hl
	add	a,e
	ld	e,a
	jr	nc,1$
	inc	d
1$:	call	px_flags
	pop	de
	pop	hl
	and	#TF_CLIMB
	ret

hero_update:
	xor	a
	ld	(moved),a
	ld	a,(hero_hurt)
	or	a
	jr	z,1$
	dec	a
	ld	(hero_hurt),a
1$:	call	hazards
	ld	a,(keys)
	and	#K_JUMP
	jr	nz,2$
	ld	(jump_latch),a
2$:	ld	a,(hero_state)
	cp	#ST_CLIMB
	jr	nz,6$
	call	climb			; two pixels a frame, as on the ground
	ld	a,(hero_state)
	cp	#ST_CLIMB
	ret	nz
	ld	a,(keys)
	and	#K_LEFT | K_RIGHT | K_JUMP
	ret	nz
	jp	climb
6$:
	call	walk
	; Onto a ladder or a rope.
	ld	a,(keys)
	and	#K_UP
	jr	z,3$
	ld	a,#4
	call	find_ladder
	jp	nz,grab
3$:	ld	a,(keys)
	and	#K_DOWN
	jr	z,4$
	ld	a,#8
	call	find_ladder
	jp	nz,grab
4$:	; Jump from the ground.
	ld	a,(hero_state)
	cp	#ST_GROUND
	jr	nz,fall
	ld	a,(keys)
	and	#K_JUMP
	jr	z,5$
	ld	a,(jump_latch)
	or	a
	jr	nz,5$
	inc	a
	ld	(jump_latch),a
	call	keep_dx
	ld	a,#-JUMP_V
	ld	(hero_vy),a
	ld	a,#ST_AIR
	ld	(hero_state),a
	jr	fall
5$:	; Still on the ground?
	ld	hl,(hero_x)
	ld	de,(hero_y)
	call	standing_at
	jp	nz,pictures
	ld	a,#ST_AIR
	ld	(hero_state),a
	call	keep_dx			; off an edge
	xor	a
	ld	(hero_vy),a
	; fall through

fall:
	ld	a,(hero_vy)
	add	a,#GRAVITY
	jp	m,1$
	cp	#MAX_FALL
	jr	c,1$
	ld	a,#MAX_FALL
1$:	ld	(hero_vy),a
	; Pixels to move: (sub + vy) / 16, keeping the fraction.
	ld	b,a
	ld	a,(hero_sub)
	add	a,b
	ld	b,a
	and	#15
	ld	(hero_sub),a
	ld	a,b
	sra	a
	sra	a
	sra	a
	sra	a
	or	a
	jp	z,pictures
	jp	p,fall_down
fall_up:
	ld	b,a
1$:	push	bc
	ld	hl,(hero_x)
	ld	de,(hero_y)
	dec	de
	call	row_solid
	pop	bc
	jr	nz,bump
	ld	(hero_y),de
	inc	b
	jr	nz,1$
	jp	pictures
bump:
	xor	a
	ld	(hero_vy),a
	jp	pictures
fall_down:
	ld	b,a
1$:	push	bc
	ld	hl,(hero_x)
	ld	de,(hero_y)
	call	standing_at
	pop	bc
	jr	nz,land
	ld	hl,(hero_y)
	inc	hl
	ld	(hero_y),hl
	djnz	1$
	jp	pictures
land:
	xor	a
	ld	(air_dx),a
	ld	(hero_vy),a
	ld	(hero_sub),a
	ld	a,#ST_GROUND
	ld	(hero_state),a
	jp	pictures

grab:
	; Stand in the middle of the ladder.
	ld	hl,(hero_x)
	inc	hl
	inc	hl
	ld	a,l
	and	#0xf8
	add	a,#2
	ld	l,a
	ld	(hero_x),hl
	xor	a
	ld	(hero_vy),a
	ld	a,#ST_CLIMB
	ld	(hero_state),a
	jp	pictures

climb:
	ld	a,(keys)
	and	#K_LEFT | K_RIGHT
	jr	z,1$
	; Off the ladder, sideways.
	ld	a,#ST_AIR
	ld	(hero_state),a
	call	keep_dx
	call	walk
	jp	pictures
1$:	ld	a,(keys)
	and	#K_JUMP
	jr	z,2$
	ld	a,(jump_latch)
	or	a
	jr	nz,2$
	inc	a
	ld	(jump_latch),a
	ld	a,#ST_AIR
	ld	(hero_state),a
	xor	a
	ld	(air_dx),a
	ld	a,#-JUMP_V / 2
	ld	(hero_vy),a
	jp	pictures
2$:	ld	a,(keys)
	and	#K_UP
	jr	z,3$
	ld	hl,(hero_x)
	ld	de,(hero_y)
	ld	a,#7
	call	climb_at
	jr	z,top			; the ladder ends
	dec	de
	call	row_solid
	jp	nz,pictures
	ld	(hero_y),de
	ld	a,#1
	ld	(moved),a
	jr	pictures
3$:	ld	a,(keys)
	and	#K_DOWN
	jr	z,pictures
	ld	hl,(hero_x)
	ld	de,(hero_y)
	ld	a,#8
	call	climb_at
	jr	nz,4$
	ld	a,#ST_AIR		; the ladder ends below: let go
	ld	(hero_state),a
	xor	a
	ld	(air_dx),a
	jr	pictures
4$:	inc	de
	ld	(hero_y),de
	ld	a,#1
	ld	(moved),a
	jr	pictures
top:
	ld	a,#ST_GROUND
	ld	(hero_state),a
	; fall through

; Keeps the direction held now for the time in the air: the keyboard
; repeats only the key pressed last, so a jump key stops the repeats of an
; arrow key.
keep_dx:
	ld	a,(keys)
	and	#K_LEFT | K_RIGHT
	cp	#K_LEFT | K_RIGHT
	jr	nz,1$
	xor	a
1$:	ld	(air_dx),a
	ret

; Z clear when there is a ladder or a rope at row hero_y + A, under the
; middle of the hero or up to 4 pixels to its side; hero_x then moves over
; it, so that grab puts the hero in its middle.
find_ladder:
	ld	(fl_row + 1),a
	ld	ix,#fl_steps
fl_next:	ld	a,(ix)
	cp	#0x80
	ret	z			; none
	ld	hl,(hero_x)
	ld	e,a
	ld	d,#0
	bit	7,a
	jr	z,fl_pos
	dec	d
fl_pos:	add	hl,de
	bit	7,h
	jr	nz,fl_skip			; past the left edge of the world
	ld	de,(hero_y)
fl_row:	ld	a,#0
	call	climb_at
	jr	z,fl_skip
	ld	(hero_x),hl
	ret				; Z clear
fl_skip:	inc	ix
	jr	fl_next
fl_steps:
	.db	0, -2, 2, -4, 4, 0x80

; Chooses the picture of the hero.
pictures:
	ld	a,(hero_state)
	cp	#ST_AIR
	ld	b,#S_HERO_JUMP_R
	jr	z,1$
	ld	b,#S_HERO_STAND_R
	ld	a,(moved)
	or	a
	jr	z,1$
	ld	a,(hero_walk)
	inc	a
	ld	(hero_walk),a
	and	#4
	ld	b,#S_HERO_WALK1_R
	jr	z,1$
	ld	b,#S_HERO_WALK2_R
1$:	ld	a,(strike)
	cp	#STRIKE_OUT
	jr	c,2$
	ld	b,#S_HERO_ATTACK_R
2$:	ld	a,(hero_hurt)
	and	#4
	jr	z,3$
	ld	b,#S_HERO_HURT_R
3$:	ld	a,(hero_dir)
	add	a,b
	ld	(hero_sprite),a
	ret

; Walks left or right, two pixels a frame.
walk:
	ld	a,(keys)
	and	#K_LEFT | K_RIGHT
	jr	nz,5$
	ld	a,(hero_state)
	cp	#ST_AIR
	ret	nz
	ld	a,(air_dx)		; in the air the hero keeps going
	or	a
	ret	z
	jr	6$
5$:	ld	b,a
	ld	a,(hero_state)
	cp	#ST_AIR
	ld	a,b
	jr	nz,6$
	ld	(air_dx),a		; a new direction in the air
6$:	cp	#K_LEFT | K_RIGHT
	ret	z
	and	#K_LEFT
	ld	(hero_dir),a		; 1 for left
	ld	b,#2
1$:	push	bc
	ld	hl,(hero_x)
	ld	de,(hero_y)
	ld	a,(hero_dir)
	or	a
	jr	z,2$
	ld	a,h
	or	l
	jr	z,3$			; the edge of the world
	dec	hl
	push	hl
	call	column_solid
	pop	hl
	jr	nz,3$
	jr	4$
2$:	push	hl
	ld	bc,#4
	add	hl,bc
	call	column_solid
	pop	hl
	jr	nz,3$
	inc	hl
4$:	ld	(hero_x),hl
	ld	a,#1
	ld	(moved),a
3$:	pop	bc
	djnz	1$
	ret

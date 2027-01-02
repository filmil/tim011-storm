; SPDX-License-Identifier: Apache-2.0
;
; The enemies and the knife.
;
; The generator places the enemies. Those near the hero are awake: each is
; an actor in a small table. The others sleep, and do not move. An enemy
; that is beaten stays beaten until the next game.
;
; A rat walks on its floor and turns at walls, at edges and at spikes. A bat
; flies to and fro and toward the hero. A spider hangs under the ceiling,
; drops when the hero is under it, and climbs up again.

	.module actors
	.hd64
	.include "world.inc"

	.globl	_enemies
	.globl	hero_x
	.globl	hero_y
	.globl	hero_dir
	.globl	hero_hp
	.globl	hero_hurt
	.globl	hero_hit
	.globl	keys
	.globl	redraw
	.globl	px_flags
	.globl	frame
	.globl	sprite_ready
	.globl	sp_slots
	.globl	sound_strike
	.globl	sound_squeak

	.globl	actors_init
	.globl	actors_sleep
	.globl	actors_update
	.globl	actors_draw
	.globl	actors
	.globl	beaten
	.globl	kills
	.globl	strike
	.globl	strike_update
	.globl	STRIKE_OUT

K_FIRE = 0x20
ACTORS = 6			; awake at once
SPRITES = 3			; drawn at once
SCAN = 4			; sleeping enemies looked at in a frame

; An actor.
A_KIND = 0			; 0 when free
A_X = 1				; its top left in world pixels
A_Y = 3
A_DIR = 5			; 0 right, 1 left
A_STATE = 6
A_TIMER = 7
A_HP = 8
A_INDEX = 9			; its number among the enemies
A_BLINK = 10			; frames since a hit, counted down
A_SPRITE = 11
A_SIZE = 12

WIDTH = 7			; all three are 7 pixels wide

; The strike: frames from the start to the next one, and the last frame in
; which the knife is out.
STRIKE = 12
STRIKE_OUT == 7

; The light is at most this far from the hero, with an enemy beside it.
NEAR_X = 60
NEAR_Y = 44

	.area	_DATA
strike:		.ds	1
kills:		.ds	1
scan_at:	.ds	1
sprites_left:	.ds	1
ad_slot:	.ds	2

	.area	_BUFFERS
actors:		.ds	ACTORS * A_SIZE
beaten:		.ds	ENEMIES		; 1 when beaten

	.area	_CODE

; A new game: all enemies are well.
actors_init:
	ld	hl,#beaten
	ld	b,#ENEMIES
	xor	a
1$:	ld	(hl),a
	inc	hl
	djnz	1$
	ld	(kills),a
	; fall through

; Puts all to sleep: they wake at their own places.
actors_sleep:
	xor	a
	ld	(strike),a
	ld	(scan_at),a
	ld	hl,#actors
	ld	b,#ACTORS * A_SIZE
1$:	ld	(hl),a
	inc	hl
	djnz	1$
	ret

actors_update:
	call	wake
	ld	ix,#actors
	ld	b,#ACTORS
au_one:
	push	bc
	ld	a,A_KIND(ix)
	or	a
	jr	z,au_next
	; Far from the hero: back to sleep.
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	ld	e,A_Y(ix)
	ld	d,A_Y + 1(ix)
	ld	b,#112
	ld	c,#100
	call	near_hero
	jr	c,1$
	ld	A_KIND(ix),#0
	jr	au_next
1$:	ld	a,A_BLINK(ix)
	or	a
	jr	z,2$
	dec	a
	ld	A_BLINK(ix),a
	jr	3$			; it stands still after a hit
2$:	call	move
3$:	call	meet
	; In the light: the light must be drawn again.
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	ld	e,A_Y(ix)
	ld	d,A_Y + 1(ix)
	ld	b,#NEAR_X
	ld	c,#NEAR_Y
	call	near_hero
	jr	nc,au_next
	ld	a,#1
	ld	(redraw),a
au_next:
	ld	de,#A_SIZE
	add	ix,de
	pop	bc
	djnz	au_one
	ret

; Carry set when world place HL, DE is less than B pixels beside and C
; above or under the hero. Uses A, DE, HL.
near_hero:
	push	de
	ld	de,(hero_x)
	call	nh_diff
	cp	b
	pop	de
	ret	nc
	ex	de,hl
	ld	de,(hero_y)
	call	nh_diff
	cp	c
	ret
; A = the distance of HL and DE, at most 255.
nh_diff:
	or	a
	sbc	hl,de
	jr	nc,1$
	ex	de,hl
	ld	hl,#0
	or	a
	sbc	hl,de
1$:	ld	a,h
	or	a
	ld	a,l
	ret	z
	ld	a,#255
	ret

; Looks at a few enemies and wakes those that are near.
wake:
	; The tile of the hero, in the code: 11 tiles beside it and 10 above or
	; under it are near.
	ld	hl,(hero_x)
	call	wk_tile
	sub	#11
	ld	(wk_x + 1),a
	ld	hl,(hero_y)
	call	wk_tile
	sub	#10
	ld	(wk_y + 1),a
	ld	b,#SCAN
wk_one:
	push	bc
	ld	a,(scan_at)
	ld	c,a
	ld	b,#0
	ld	hl,#beaten
	add	hl,bc
	ld	a,(hl)
	or	a
	jr	nz,wk_next
	; Its place.
	ld	hl,#_enemies
	add	hl,bc
	add	hl,bc
	add	hl,bc
	ld	a,(hl)
	ld	e,a
wk_x:	sub	#0
	cp	#23
	jr	nc,wk_next
	inc	hl
	ld	a,(hl)
	ld	d,a
wk_y:	sub	#0
	cp	#21
	jr	nc,wk_next
	inc	hl
	ld	a,(hl)
	ld	(wk_kind + 1),a
	ld	l,d
	ld	h,#0
	ld	d,h
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ex	de,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl			; HL = x, DE = y in pixels
	call	wk_awake
	jr	z,wk_next		; awake, or no room
	; IY = a free actor.
	ld	A_X(iy),l
	ld	A_X + 1(iy),h
	ld	A_INDEX(iy),c
	xor	a
	ld	A_STATE(iy),a
	ld	A_TIMER(iy),a
	ld	A_BLINK(iy),a
	ld	a,c
	and	#1
	ld	A_DIR(iy),a
wk_kind:
	ld	a,#0
	ld	A_KIND(iy),a
	cp	#EN_RAT
	jr	nz,1$
	ld	hl,#4			; its feet on the floor
	add	hl,de
	ex	de,hl
1$:	ld	A_Y(iy),e
	ld	A_Y + 1(iy),d
	cp	#EN_SPIDER
	ld	a,#1
	jr	nz,2$
	inc	a			; a spider takes two hits
2$:	ld	A_HP(iy),a
	ld	A_SPRITE(iy),#S_BAT1
wk_next:
	ld	a,(scan_at)
	inc	a
	cp	#ENEMIES
	jr	c,3$
	xor	a
3$:	ld	(scan_at),a
	pop	bc
	dec	b
	jp	nz,wk_one
	ret

; A = HL / 8.
wk_tile:
	ld	a,l
	srl	h
	rra
	srl	h
	rra
	srl	h
	rra
	ret

; Z set when enemy C is awake or no actor is free; else IY = a free one.
; Keeps BC, DE, HL.
wk_awake:
	push	hl
	push	de
	ld	hl,#0
	ld	iy,#actors
	ld	de,#A_SIZE
	ld	b,#ACTORS
1$:	ld	a,A_KIND(iy)
	or	a
	jr	nz,2$
	push	iy
	pop	hl
	jr	3$
2$:	ld	a,A_INDEX(iy)
	cp	c
	jr	z,4$			; awake
3$:	add	iy,de
	djnz	1$
	push	hl
	pop	iy
	ld	a,h
	or	l
4$:	pop	de
	pop	hl
	ld	b,#0
	ret

; Moves the actor IX by its kind.
move:
	ld	a,A_KIND(ix)
	cp	#EN_RAT
	jr	z,rat
	cp	#EN_BAT
	jp	z,bat
	jp	spider

rat:
	; One of two pictures.
	ld	a,(frame)
	and	#4
	rrca
	add	a,#S_RAT1_R
	add	a,A_DIR(ix)
	ld	A_SPRITE(ix),a
	; The pixel before its nose, and the floor under it.
	call	ahead
	push	hl
	push	de
	inc	de
	call	px_flags
	pop	de
	pop	hl
	and	#TF_SOLID | TF_HURTS
	jr	nz,turn
	inc	de
	inc	de
	inc	de
	inc	de
	call	px_flags
	and	#TF_SOLID | TF_PLAT | TF_CLIMB
	jr	z,turn
	jr	step
turn:
	ld	a,A_DIR(ix)
	xor	#1
	ld	A_DIR(ix),a
	ret

; HL, DE = the pixel just before the actor, at its top row.
ahead:
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	ld	e,A_Y(ix)
	ld	d,A_Y + 1(ix)
	ld	a,A_DIR(ix)
	or	a
	jr	z,1$
	dec	hl
	ret
1$:	ld	bc,#WIDTH
	add	hl,bc
	ret

; One pixel in its direction.
step:
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	ld	a,A_DIR(ix)
	or	a
	jr	z,1$
	dec	hl
	dec	hl
1$:	inc	hl
	ld	A_X(ix),l
	ld	A_X + 1(ix),h
	ret

bat:
	call	ahead
	inc	de
	inc	de
	call	px_flags
	and	#TF_SOLID
	push	af
	call	nz,turn
	pop	af
	call	z,step
	; Now and then it turns to the hero.
	inc	A_TIMER(ix)
	ld	a,A_TIMER(ix)
	and	#31
	jr	nz,1$
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	ld	de,(hero_x)
	or	a
	sbc	hl,de
	ld	a,#1
	jr	nc,2$
	xor	a
2$:	ld	A_DIR(ix),a
1$:	; Up and down: toward the height of the hero, or just over it and just
	; under it in turns, every second frame.
	ld	a,A_TIMER(ix)
	rrca
	jr	c,6$
	and	#8
	ld	c,a			; 0 or 8
	ld	b,#0
	ld	l,A_Y(ix)
	ld	h,A_Y + 1(ix)
	ld	de,#4
	add	hl,de
	or	a
	sbc	hl,bc			; 4 under it or 4 over it
	ld	de,(hero_y)
	or	a
	sbc	hl,de
	jr	z,6$
	jr	nc,5$
4$:	; Down, unless something is there.
	ld	a,#4
	call	beside
	jr	nz,6$
	inc	de
	jr	7$
5$:	ld	a,#-1
	call	beside
	jr	nz,6$
	dec	de
7$:	ld	A_Y(ix),e
	ld	A_Y + 1(ix),d
6$:	ld	a,(frame)
	and	#4
	rrca
	rrca
	add	a,#S_BAT1
	ld	A_SPRITE(ix),a
	ret

; NZ when a tile A pixels under the top of the actor is solid, at its left
; or at its right. DE = its row.
beside:
	ld	l,A_Y(ix)
	ld	h,A_Y + 1(ix)
	push	hl
	ld	e,a
	rla
	sbc	a,a
	ld	d,a
	add	hl,de
	ex	de,hl
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	push	hl
	push	de
	call	px_flags
	pop	de
	pop	hl
	and	#TF_SOLID
	jr	nz,1$
	ld	bc,#WIDTH - 1
	add	hl,bc
	call	px_flags
	and	#TF_SOLID
1$:	pop	de
	ret

spider:
	ld	A_SPRITE(ix),#S_SPIDER
	ld	a,A_STATE(ix)
	or	a
	jr	z,sp_hang
	dec	a
	jr	z,sp_drop
	dec	a
	jr	z,sp_wait
	; Up again, every second frame.
	ld	a,(frame)
	rrca
	ret	c
	ld	a,#-1
	call	beside
	jr	nz,1$
	dec	de
	ld	A_Y(ix),e
	ld	A_Y + 1(ix),d
	ret
1$:	ld	A_STATE(ix),#0
	ret
sp_hang:
	; The hero under it, not more than 80 pixels down?
	ld	hl,(hero_y)
	ld	e,A_Y(ix)
	ld	d,A_Y + 1(ix)
	or	a
	sbc	hl,de
	ret	c
	ld	a,h
	or	a
	ret	nz
	ld	a,l
	cp	#80
	ret	nc
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	ld	de,(hero_x)
	call	nh_diff
	cp	#18
	ret	nc
	ld	A_STATE(ix),#1
	ret
sp_drop:
	ld	b,#2
1$:	push	bc
	ld	a,#5
	call	beside
	pop	bc
	jr	nz,2$
	inc	de
	ld	A_Y(ix),e
	ld	A_Y + 1(ix),d
	djnz	1$
	ret
2$:	ld	A_STATE(ix),#2
	ld	A_TIMER(ix),#25
	ret
sp_wait:
	dec	A_TIMER(ix)
	ret	nz
	ld	A_STATE(ix),#3
	ret

; The knife: out for a few frames after a key, then it must be drawn back.
strike_update:
	ld	a,(strike)
	or	a
	jr	z,1$
	dec	a
	ld	(strike),a
	ld	a,#1
	ld	(redraw),a
	ret
1$:	ld	a,(keys)
	and	#K_FIRE
	ret	z
	ld	a,#STRIKE
	ld	(strike),a
	ld	(redraw),a
	jp	sound_strike

; The actor IX and the hero: a hit with the knife, or a bite.
meet:
	; Rows first: both need the enemy within a few rows of the hero.
	ld	l,A_Y(ix)
	ld	h,A_Y + 1(ix)
	ld	de,(hero_y)
	or	a
	sbc	hl,de
	ld	de,#6
	add	hl,de			; -6 .. 9 rows under its top
	ld	a,h
	or	a
	ret	nz
	ld	a,l
	cp	#16
	ret	nc
	ld	(mt_row + 1),a
	; HL = the enemy's left less the hero's.
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	ld	de,(hero_x)
	or	a
	sbc	hl,de
	ld	a,(strike)
	cp	#STRIKE_OUT
	jr	c,mt_bite
	ld	a,A_BLINK(ix)
	or	a
	ret	nz
	; The reach of the knife: up to 13 pixels before the left of the hero, and
	; not behind it.
	push	hl
	ld	de,#2
	ld	a,(hero_dir)
	or	a
	jr	z,1$
	ld	de,#15
1$:	add	hl,de
	ld	a,h
	or	a
	ld	a,l
	pop	hl
	jr	nz,mt_bite
	cp	#16
	jr	nc,mt_bite
	; A hit.
	dec	A_HP(ix)
	jr	z,2$
	ld	A_BLINK(ix),#14
	jp	sound_squeak
2$:	ld	A_KIND(ix),#0
	ld	c,A_INDEX(ix)
	ld	b,#0
	ld	hl,#beaten
	add	hl,bc
	ld	(hl),#1
	ld	hl,#redraw
	ld	(hl),#1
	; Every fourth one gives a heart back.
	ld	hl,#kills
	inc	(hl)
	ld	a,(hl)
	and	#3
	jr	nz,3$
	ld	hl,#hero_hp
	ld	a,(hl)
	cp	#HP_FULL
	jr	nc,3$
	inc	(hl)
3$:	jp	sound_squeak
mt_bite:
	ld	a,A_BLINK(ix)
	or	a
	ret	nz
	ld	de,#5			; the bodies touch by two pixels or more
	add	hl,de
	ld	a,h
	or	a
	ret	nz
	ld	a,l
	cp	#8
	ret	nc
mt_row:	ld	a,#0
	sub	#3
	cp	#10			; -3 .. 6 rows under its top
	ret	nc
	jp	hero_hit

; Makes the awake enemies near the light and the knife ready to be drawn.
actors_draw:
	ld	hl,#sp_slots
	ld	(ad_slot),hl
	; The knife, in the first slot.
	ld	a,(strike)
	cp	#STRIKE_OUT
	jr	c,2$
	ld	iy,#sp_slots
	ld	hl,(hero_x)
	ld	de,#6
	ld	a,(hero_dir)
	or	a
	jr	z,1$
	ld	de,#-6
1$:	add	hl,de
	ld	de,(hero_y)
	inc	de
	inc	de
	ld	a,(hero_dir)
	add	a,#S_KNIFE_R
	call	sprite_ready
2$:	call	ad_next_slot
	ld	a,#SPRITES
	ld	(sprites_left),a
	ld	ix,#actors
	ld	b,#ACTORS
ad_one:
	push	bc
	ld	a,A_KIND(ix)
	or	a
	jr	z,ad_next
	ld	a,A_BLINK(ix)
	and	#2
	jr	nz,ad_next		; it blinks after a hit
	ld	l,A_X(ix)
	ld	h,A_X + 1(ix)
	ld	e,A_Y(ix)
	ld	d,A_Y + 1(ix)
	push	hl
	push	de
	ld	b,#NEAR_X
	ld	c,#NEAR_Y
	call	near_hero
	pop	de
	pop	hl
	jr	nc,ad_next
	ld	a,(sprites_left)
	or	a
	jr	z,ad_next
	dec	a
	ld	(sprites_left),a
	ld	iy,(ad_slot)
	ld	a,A_SPRITE(ix)
	push	ix
	call	sprite_ready
	pop	ix
	call	ad_next_slot
ad_next:
	ld	de,#A_SIZE
	add	ix,de
	pop	bc
	djnz	ad_one
	ret

ad_next_slot:
	ld	hl,(ad_slot)
	ld	de,#10			; SLOT_BYTES in sprites.s
	add	hl,de
	ld	(ad_slot),hl
	ret

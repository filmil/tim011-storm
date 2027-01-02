; SPDX-License-Identifier: Apache-2.0
;
; The keyboard and the joystick.
;
; The keyboard sends a code when a key goes down and repeats it while the
; key is held, but it sends nothing when the key goes up. The game sets a
; short repeat delay and a fast repeat, and takes a key as held while its
; codes keep coming. The joystick on the sound card gives true presses and
; releases.

	.module input
	.hd64

	.globl	keys
	.globl	quit
	.globl	weapon_pick
	.globl	help_want
	.globl	map_want
	.globl	input_init
	.globl	input_read
	.globl	back_off
	.globl	back_apply

K_LEFT = 0x01
K_RIGHT = 0x02
K_UP = 0x04
K_DOWN = 0x08
K_JUMP = 0x10
K_FIRE = 0x20

STAT1 = 0x05			; ASCI channel 1 status; bit 1: ready to send
TDR1 = 0x07			; ASCI channel 1 data out, to the keyboard
AY_SEL = 0xfc
AY_PORT_A = 14

HOLD_FIRST = 14			; frames a key counts as held after its first code
HOLD_REPEAT = 5			; and after a repeat

	.area	_DATA
; Frames left for each key: left, right, up, down, jump, fire.
held:		.ds	6
last_code:	.ds	1
back_off:	.ds	1		; set: open air is black even in the light
weapon_pick:	.ds	1		; a weapon number key, 1 .. 9, or 0
help_want:	.ds	1		; set: H was pressed
map_want:	.ds	1		; set: M was pressed

	.area	_CODE

; Sets the keyboard to repeat soon and fast: the bytes 00h, A1h, as
; KBD.COM sends them for autorepeat, short delay, high speed, no click.
input_init:
	xor	a
	call	kbd_send
	ld	a,#0xa1
	; fall through

; Sends A to the keyboard. Gives up after a while when the line is not
; ready, as on a machine without this keyboard.
kbd_send:
	ld	c,a
	ld	hl,#2000		; a byte takes about 1 ms at 9600 baud
1$:	in0	a,(STAT1)
	and	#2
	jr	nz,2$
	dec	hl
	ld	a,h
	or	l
	jr	nz,1$
	ret
2$:	out0	(TDR1),c
	ret

; Reads the keys waiting and the joystick into `keys`.
input_read:
	xor	a
	ld	(weapon_pick),a
	; Count down the held keys.
	ld	hl,#held
	ld	b,#6
1$:	ld	a,(hl)
	or	a
	jr	z,2$
	dec	(hl)
2$:	inc	hl
	djnz	1$
ir_key:
	ld	c,#6
	ld	e,#0xff
	call	5			; direct console input: 0 when nothing waits
	or	a
	jr	z,ir_done
	call	key_code
	jr	ir_key
ir_done:
	; The keys held now.
	ld	hl,#held
	ld	b,#6
	ld	c,#1
	ld	d,#0
3$:	ld	a,(hl)
	or	a
	jr	z,4$
	ld	a,d
	or	c
	ld	d,a
4$:	sla	c
	inc	hl
	djnz	3$
	; The joystick: active low, bit 0 right, 1 left, 2 down, 3 up,
	; buttons in bits 4, 5 and 7.
	ld	a,#AY_PORT_A
	out	(AY_SEL),a
	in	a,(AY_SEL)
	cpl
	ld	e,a
	bit	0,e
	jr	z,5$
	set	1,d
5$:	bit	1,e
	jr	z,6$
	set	0,d
6$:	bit	2,e
	jr	z,7$
	set	3,d
7$:	bit	3,e
	jr	z,8$
	set	2,d
8$:	bit	4,e
	jr	z,9$
	set	4,d
9$:	ld	a,e
	and	#0xa0
	jr	z,10$
	set	5,d
10$:	ld	a,d
	ld	(keys),a
	ret

; Handles the key code A.
key_code:
	cp	#0x1b			; Escape ends the game
	jr	nz,1$
	ld	(quit),a
	ret
1$:	cp	#'H'			; H or h: the help
	jr	z,kc_help
	cp	#'h'
	jr	nz,kc_m
kc_help:
	ld	(help_want),a
	ret
kc_m:	cp	#'M'			; M or m: the map
	jr	z,kc_map
	cp	#'m'
	jr	nz,kc_b
kc_map:
	ld	(map_want),a
	ret
kc_b:	cp	#'B'			; B or b: the back wall on or off
	jr	z,kc_back
	cp	#'b'
	jr	nz,kc_digit
kc_back:
	ld	a,(back_off)
	xor	#1
	ld	(back_off),a
	jp	back_apply
kc_digit:
	cp	#'1'
	jr	c,2$
	cp	#'9' + 1
	jr	nc,2$
	sub	#'0'
	ld	(weapon_pick),a
	ret
2$:	cp	#'a'
	jr	c,3$
	cp	#'z' + 1
	jr	nc,3$			; the arrow keys send C1h to C4h
	sub	#0x20			; upper case
3$:	ld	hl,#key_map
4$:	ld	c,(hl)
	inc	hl
	ld	b,(hl)			; the held slot
	inc	hl
	inc	c
	dec	c
	ret	z			; not a game key
	cp	c
	jr	nz,4$
	; A repeat of the key seen last keeps it held a short while; the
	; first code must last until the repeats start.
	ld	hl,#held
	ld	c,b
	ld	b,#0
	add	hl,bc
	ld	c,a
	ld	a,(last_code)
	cp	c
	ld	a,c
	ld	(last_code),a
	ld	a,#HOLD_REPEAT
	jr	z,5$
	ld	a,(hl)
	or	a
	ld	a,#HOLD_REPEAT
	jr	nz,5$
	ld	a,#HOLD_FIRST
5$:	ld	(hl),a
	ret

; Key codes and the slots they hold. The arrow keys of the TIM-011 send
; C1h (up), C2h (down), C3h (right) and C4h (left). Ctrl-S, Ctrl-D, Ctrl-E
; and Ctrl-X work too, as WordStar has them.
key_map:
	.db	'A',0, 'D',1, 'W',2, 'S',3
	.db	0xc4,0, 0xc3,1, 0xc1,2, 0xc2,3
	.db	'J',0, 'L',1, 'I',2, 'K',3
	.db	0x13,0, 0x04,1, 0x05,2, 0x18,3
	.db	' ',4, 'F',5, 0x0d,5
	.db	0

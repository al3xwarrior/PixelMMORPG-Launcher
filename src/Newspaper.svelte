<script lang="ts">
	import type { Snippet } from 'svelte';
	import texture from './art/Paper.webp';

	/** How it gets on the table: folded and spinning, then it lies there, then it opens. */
	let { state, page, below }: { state: 'waiting' | 'flying' | 'opening' | 'open'; page: Snippet; below: Snippet } = $props();
	const whole = $derived(state === 'open');
</script>

<div class={['throw', state]}>
	<div class="shadow"></div>
	<div class="paper">
		{#if whole}
			<div class="sheet" style:background-image="url({texture})">{@render page()}</div>
			{@render below()}
		{:else}
			<!-- Two halves of the same page; the lower one is folded over the upper one, back side up. -->
			<div class="half upper" inert>
				<div class="sheet" style:background-image="url({texture})">{@render page()}</div>
			</div>
			<div class="flap" inert>
				<div class="half lower"><div class="sheet" style:background-image="url({texture})">{@render page()}</div></div>
				<div class="half back">
					<div class="sheet" style:background-image="url({texture})">
						<div class="print"><b>Wanted: one head</b><i></i><b>Lost and found</b><i></i><b>Swords, hardly used</b><i></i></div>
					</div>
				</div>
			</div>
		{/if}
	</div>
</div>

<style>
	.throw {
		--wide: 876px;
		--high: 572px;
		position: absolute;
		left: 50%;
		top: 50%;
		width: var(--wide);
		height: var(--high);
		margin: calc(var(--high) / -2 - 9px) calc(var(--wide) / -2);
		transform: rotate(-1.6deg);
		perspective: 1500px;
	}
	.waiting { visibility: hidden; }
	.paper { position: absolute; inset: 0; transform-style: preserve-3d; }
	.sheet { width: var(--wide); height: var(--high); background-size: 100% 100%; position: relative; }
	.shadow { position: absolute; inset: 9px 3px -7px 7px; background: #1a0a05; opacity: 0.5; filter: blur(8px); }
	.half { position: absolute; left: 0; width: 100%; height: 50%; overflow: hidden; }
	.upper { top: 0; }
	.flap { position: absolute; inset: 50% 0 0; transform-origin: 50% 0; transform-style: preserve-3d; transform: rotateX(179.9deg); }
	.flap .half { height: 100%; inset: 0; backface-visibility: hidden; }
	.lower .sheet { margin-top: calc(var(--high) / -2); }
	.back { transform: rotateX(180deg); }
	.back .sheet { filter: brightness(0.95); }

	.flying .paper { animation: fly 940ms cubic-bezier(0.3, 0.2, 0.6, 1) both; }
	@keyframes fly {
		0% { transform: translate3d(430px, 470px, 560px) rotateX(38deg) rotateY(-30deg) rotateZ(-330deg); }
		78% { transform: translate3d(-14px, 128px, 40px) rotateX(-7deg) rotateY(5deg) rotateZ(9deg); }
		90% { transform: translate3d(2px, 143px, 0) rotateZ(-1.5deg); }
		95% { transform: translate3d(0, 142px, 7px) rotateX(2deg) rotateZ(-0.6deg); }
		100% { transform: translate3d(0, 143px, 0); }
	}
	.flying .shadow { animation: near 940ms cubic-bezier(0.3, 0.2, 0.6, 1) both; }
	/* The shadow of something high up is far away and vague. */
	@keyframes near {
		0% { transform: translate(560px, 660px) rotate(-330deg) scale(1.1); opacity: 0; inset: 9px 3px 50% 7px; filter: blur(40px); }
		78% { transform: translate(14px, 160px) rotate(9deg); opacity: 0.35; inset: 9px 3px 50% 7px; filter: blur(18px); }
		90%, 100% { transform: translate(0, 143px); opacity: 0.5; inset: 9px 3px calc(50% - 7px) 7px; filter: blur(8px); }
	}
	.opening .paper { animation: settle 520ms cubic-bezier(0.4, 0, 0.3, 1) both; }
	@keyframes settle { 0% { transform: translateY(143px); } 100% { transform: none; } }
	.opening .flap { animation: unfold 520ms cubic-bezier(0.45, 0, 0.35, 1) both; }
	@keyframes unfold { 0% { transform: rotateX(179.9deg); } 86% { transform: rotateX(-4deg); } 100% { transform: none; } }
	.opening .shadow { animation: spread 520ms cubic-bezier(0.4, 0, 0.3, 1) both; }
	@keyframes spread { 0% { transform: translateY(143px); bottom: calc(50% - 7px); } 100% { transform: none; bottom: -7px; } }

	/* The back page, upside down for whoever holds it, so the right way up here. */
	.print { position: absolute; inset: 24px 40px calc(50% + 24px); columns: 3; column-gap: 26px; column-rule: 1px solid #1b213666; rotate: 0deg; }
	.print b { display: block; font: 24px/1.05 'Alfa Slab One'; margin-bottom: 8px; break-inside: avoid; }
	.print i { display: block; height: 150px; margin-bottom: 10px; break-inside: avoid; opacity: 0.42; background: repeating-linear-gradient(var(--ink) 0 2px, transparent 2px 9px); }
</style>

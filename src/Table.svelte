<script lang="ts">
	import coins from './art/Coins.webp';
	import lantern from './art/Lantern.webp';
	import mug from './art/Mug.webp';
	import places from './art/places.json';
	import potion from './art/Potion.webp';
	import table from './art/Table.webp';

	/** hit: the paper just came down, and everything on the table feels it. */
	let { hit }: { hit: boolean } = $props();
	const things = [
		{ name: 'Lantern', picture: lantern },
		{ name: 'Mug', picture: mug },
		{ name: 'Coins', picture: coins },
		{ name: 'Potion', picture: potion }
	] as const;
	// Always the same dust, so it's drawn the same after every change.
	const dust = Array.from({ length: 26 }, (_, i) => {
		const angle = i * 2.4;
		return { x: Math.cos(angle) * (430 + (i % 5) * 34), y: Math.sin(angle) * (285 + (i % 4) * 26), late: (i % 6) * 18 };
	});
</script>

<!-- The window has no title bar, so the table moves it. -->
<div class={['table', { hit }]} data-tauri-drag-region style:background-image="url({table})">
	<div class="glow" data-tauri-drag-region></div>
	{#each things as { name, picture }}
		<img class={['thing', name]} src={picture} alt="" data-tauri-drag-region draggable="false"
			style:left="{places[name][0]}%" style:top="{places[name][1]}%" style:width="{places[name][2]}%" style:height="{places[name][3]}%" />
	{/each}
	<div class="steam" data-tauri-drag-region>{#each { length: 5 }}<i></i>{/each}</div>
	{#if hit}
		{#each dust as { x, y, late }}<i class="dust" style:--x="{x}px" style:--y="{y}px" style:animation-delay="{late}ms"></i>{/each}
	{/if}
</div>

<style>
	.table { position: absolute; inset: 0; background-size: 100% 100%; }
	.table.hit { animation: jolt 260ms steps(6); }
	@keyframes jolt { 20% { translate: 3px 5px; } 45% { translate: -3px -3px; } 70% { translate: 2px 2px; } }
	.thing { position: absolute; }
	.hit .thing { animation: hop 420ms cubic-bezier(0.3, 0, 0.6, 1); }
	.hit .Coins { animation-duration: 560ms; --high: -20px; --turn: 9deg; }
	.hit .Potion { --turn: -5deg; animation-delay: 30ms; }
	.hit .Lantern { --high: -5px; --turn: 1deg; }
	@keyframes hop {
		35% { transform: translateY(var(--high, -11px)) rotate(var(--turn, 3deg)); }
		72% { transform: none; }
		84% { transform: translateY(calc(var(--high, -11px) * 0.22)); }
	}
	.glow {
		position: absolute;
		inset: 0;
		background: radial-gradient(circle at 5% 12%, #ffb24a70 0%, #ff8c2830 22%, transparent 48%);
		mix-blend-mode: screen;
		animation: flicker 3.4s steps(1) infinite;
	}
	@keyframes flicker { 0%, 100% { opacity: 0.8; } 12% { opacity: 1; } 19% { opacity: 0.7; } 27% { opacity: 0.95; } 55% { opacity: 0.85; } 63% { opacity: 1; } 71% { opacity: 0.75; } }
	.steam { position: absolute; left: 93.5%; top: 17%; }
	.steam i {
		position: absolute;
		width: 9px;
		height: 9px;
		background: #fff;
		opacity: 0;
		animation: rise 4s steps(16) infinite;
	}
	.steam i:nth-child(2) { left: 14px; animation-delay: 0.8s; }
	.steam i:nth-child(3) { left: -11px; animation-delay: 1.6s; }
	.steam i:nth-child(4) { left: 6px; animation-delay: 2.4s; }
	.steam i:nth-child(5) { left: 20px; animation-delay: 3.2s; }
	@keyframes rise { 15% { opacity: 0.34; } 100% { opacity: 0; transform: translate(-12px, -84px) scale(2.2); } }
	.dust {
		position: absolute;
		left: 50%;
		top: 50%;
		width: 12px;
		height: 12px;
		margin: -6px;
		background: #e6c79a;
		opacity: 0;
		animation: puff 620ms steps(12) both;
	}
	@keyframes puff {
		0% { opacity: 0.75; transform: translate(calc(var(--x) * 0.9), calc(var(--y) * 0.9)); }
		100% { opacity: 0; transform: translate(calc(var(--x) * 1.14), calc(var(--y) * 1.16)) scale(0.3); }
	}
	@media (prefers-reduced-motion: reduce) { .glow, .steam i { animation: none; } }
</style>

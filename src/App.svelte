<script lang="ts">
  import Banner from "./shell/Banner.svelte";
  import EdgeLight from "./shell/EdgeLight.svelte";
  import Notch from "./shell/Notch.svelte";
  import Settings from "./shell/Settings.svelte";

  const gexiView = (window as { __GEXI_VIEW__?: string }).__GEXI_VIEW__;
  const isSettings = gexiView === "settings" || window.location.hash === "#settings";
  const isBanner = gexiView === "banner";
  const isEdgeLight = gexiView === "edgelight";
</script>

{#if isSettings}
  <Settings />
{:else if isBanner}
  <Banner />
{:else if isEdgeLight}
  <EdgeLight />
{:else}
  <Notch />
{/if}

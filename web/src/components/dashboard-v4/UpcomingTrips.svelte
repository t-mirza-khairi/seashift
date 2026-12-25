<script lang="ts">
  import Card from "../ui/Card.svelte";
  import Badge from "../ui/Badge.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import type { TripFilter, TripRow } from "../../lib/types/dashboard";

  let { trips, filter = $bindable(), onSelect }: {
    trips: TripRow[];
    filter: TripFilter;
    onSelect: (id: string) => void;
  } = $props();
  const filters: TripFilter[] = ["Semua Trip", "Terdampak", "Terjadwal"];
  const rows = $derived(trips.filter(t => filter === "Semua Trip" || t.affected === (filter === "Terdampak")));
</script>

<Card class="overflow-hidden p-0">
  <div class="overview-heading">
    <h2>Trip mendatang</h2>
    <select bind:value={filter} aria-label="Filter Trip">
      {#each filters as choice}
        <option>{choice}</option>
      {/each}
    </select>
  </div>
  <table aria-label="Jadwal trip mendatang">
    <thead>
      <tr><th>Nama Trip</th><th>Keberangkatan</th><th>Kapal</th><th>Peserta</th><th>Status</th></tr>
    </thead>
    <tbody>
      {#each rows as row (row.id)}
        <tr>
          <td>
            <button onclick={() => onSelect(row.id)}>
              <span class="photo" data-photo={row.photo}></span>
              <span>{row.name}<small>{row.vessel} · {row.passengers} orang</small></span>
              <Icon name="chevron-right" class="next" size={16} />
            </button>
          </td>
          <td><time datetime={row.departure_at}>{row.date}</time></td>
          <td>{row.vessel}</td>
          <td>{row.passengers} orang</td>
          <td><Badge tone={row.affected ? "danger" : "info"}>{row.affected ? "Terdampak" : "Terjadwal"}</Badge></td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if !rows.length}<p class="overview-empty">Tidak ada trip untuk filter ini.</p>{/if}
</Card>

<style>
  .overview-heading { padding: 17px 22px; flex-wrap: wrap; }
  select { border: 1px solid var(--ss-line); border-radius: 10px; padding: 7px 10px; font-size: 12px; font-weight: 600; cursor: pointer; }
  table { width: 100%; text-align: left; font-size: 13px; }
  tr { border-top: 1px solid #edf1f1; position: relative; }
  tbody tr:hover, tbody tr:focus-within { background: #f4faf8; }
  th { background: #f6f9f8; color: var(--ss-muted); font-weight: 600; font-size: 12px; }
  th, td { padding: 12px 8px; }
  :is(th,td):first-child { padding-left: 22px; }
  :is(th,td):last-child { padding-right: 46px; }
  button { display: flex; align-items: center; gap: 10px; font-weight: 600; cursor: pointer; text-align: left; }
  button::after { content: ""; position: absolute; inset: 0; }
  button :global(.next) { position: absolute; right: 20px; color: var(--ss-muted); }
  small { display: none; }
  .photo { flex: none; width: 49px; height: 38px; border-radius: 9px; background: url("./trips.jpg") 0 0 / 232% 202% no-repeat; }
  .photo[data-photo="1"] { background-position: 100% 0; }
  .photo[data-photo="2"] { background-position: 0 100%; }
  .photo[data-photo="3"] { background-position: 100% 100%; }
  @container (max-width: 750px) {
    :is(th,td):nth-child(3), :is(th,td):nth-child(4) { display: none; }
    small { display: block; font-size: 11px; color: var(--ss-muted); font-weight: 400; margin-top: 2px; }
  }
  @container (max-width: 550px) {
    .overview-heading { padding: 14px; }
    thead { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
    button :global(.next) { display: none; }
    table, tbody { display: block; }
    tr { display: grid; grid-template-columns: 1fr auto; gap: 5px; padding: 12px 14px; align-items: center; }
    td, td:first-child, td:last-child { padding: 0; }
    td:nth-child(2) { grid-column: 1; font-size: 11px; color: var(--ss-muted); padding-left: 49px; }
    td:last-child { grid-column: 2; grid-row: 1 / 3; }
    .photo { width: 39px; }
    td :global(.ss-badge) { font-size: 10px; padding-inline: 7px; }
  }
  @container (max-width: 335px) {
    .photo { display: none; }
    td:nth-child(2) { padding: 0; }
  }
</style>

<script lang="ts">
  import { formatRupiah } from "../../lib/format";
  import type { CashSimulation } from "../../lib/types/cases";

  let { simulation }: { simulation: CashSimulation } = $props();

  const rows = $derived([
    { label: "Semua ikut", value: simulation.all_join },
    { label: "Semua refund", value: simulation.all_refund },
    { label: "Campuran perkiraan", value: simulation.mixed },
  ]);
</script>

<div class="cash">
  <table>
    <caption>Simulasi Kas</caption>
    <thead>
      <tr>
        <th scope="col">Skenario</th>
        <th scope="col">Dana tertahan</th>
        <th scope="col">Uang keluar</th>
        <th scope="col">Biaya vendor hangus</th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.label)}
        <tr>
          <th scope="row">{row.label}</th>
          <td data-label="Dana tertahan">{formatRupiah(row.value.held)}</td>
          <td data-label="Uang keluar">{formatRupiah(row.value.out)}</td>
          <td data-label="Biaya vendor hangus">{formatRupiah(row.value.vendor_lost)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <p>Dihitung dari Kebijakan Pembatalan, tidak dapat diubah.</p>
</div>

<style>
  .cash {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  caption {
    padding-bottom: 6px;
    text-align: left;
    font-weight: 600;
  }
  th, td {
    padding: 8px 10px;
    border-bottom: 1px solid var(--ss-line);
    text-align: right;
    white-space: nowrap;
  }
  th:first-child {
    text-align: left;
  }
  thead th {
    color: var(--ss-muted);
    font-weight: 600;
  }
  tbody th {
    font-weight: 500;
  }
  p {
    margin-top: 6px;
    color: var(--ss-muted);
    font-size: 12px;
  }
  /* Layar sempit: setiap skenario menjadi blok berlabel agar tidak perlu digeser. */
  @media (max-width: 560px) {
    thead {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
    tr {
      display: block;
      padding: 8px 0;
      border-bottom: 1px solid var(--ss-line);
    }
    tbody th, td {
      display: flex;
      justify-content: space-between;
      gap: 12px;
      padding: 2px 0;
      border: 0;
    }
    td::before {
      content: attr(data-label);
      color: var(--ss-muted);
    }
  }
</style>

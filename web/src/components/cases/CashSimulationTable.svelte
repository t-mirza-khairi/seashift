<script lang="ts">
  import { formatRupiah } from "../../lib/format";
  import type { CashSimulation } from "../../lib/api/cases";

  let { simulation }: { simulation: CashSimulation } = $props();

  const rows = $derived([
    { label: "Semua ikut", value: simulation.all_join },
    { label: "Campuran perkiraan", value: simulation.mixed },
    { label: "Semua refund", value: simulation.all_refund },
  ]);
</script>

<div class="cash">
  <table>
    <caption>Simulasi Kas</caption>
    <thead>
      <tr>
        <th scope="col">Skenario</th>
        <th scope="col">Kas ditahan</th>
        <th scope="col">Kas keluar</th>
        <th scope="col">Biaya Vendor hangus</th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.label)}
        <tr>
          <th scope="row">{row.label}</th>
          <td data-label="Kas ditahan">{formatRupiah(row.value.held)}</td>
          <td data-label="Kas keluar">{formatRupiah(row.value.out)}</td>
          <td data-label="Biaya Vendor hangus">{formatRupiah(row.value.vendor_lost)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <p>Kas ditahan: uang Peserta di Operator (ikut atau voucher). Nominal dihitung otomatis dari Kebijakan Pembatalan.</p>
</div>

<style>
  .cash {
    min-width: 0;
  }
  /* Mobile-first: setiap skenario menjadi blok berlabel agar tidak ada gulir horizontal di 375 px. */
  table,
  caption,
  tbody {
    display: block;
    width: 100%;
  }
  table {
    border-collapse: collapse;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  caption {
    padding-bottom: 6px;
    text-align: left;
    font-weight: 600;
  }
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
  tbody th,
  td {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 2px 0;
    border: 0;
    white-space: normal;
  }
  tbody th {
    font-weight: 500;
    text-align: left;
  }
  td {
    text-align: right;
  }
  td::before {
    content: attr(data-label);
    color: var(--ss-muted);
    text-align: left;
  }
  p {
    margin-top: 6px;
    color: var(--ss-muted);
    font-size: 12px;
  }
  @media (min-width: 640px) {
    .cash {
      overflow-x: auto;
    }
    table {
      display: table;
    }
    caption {
      display: table-caption;
    }
    thead {
      position: static;
      width: auto;
      height: auto;
      overflow: visible;
      clip-path: none;
      display: table-header-group;
    }
    tbody {
      display: table-row-group;
    }
    tr {
      display: table-row;
      padding: 0;
      border-bottom: 0;
    }
    th,
    td {
      display: table-cell;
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
    td::before {
      content: none;
    }
  }
</style>

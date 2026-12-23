/**
 * Remote Devices: expose this machine, discover peers on the LAN, pair and
 * connect. Discovery and manual address entry are independent paths.
 */

import { KeyRound, Link2, Plug, RefreshCw, ShieldCheck, Unplug, Wifi } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, EmptyState, ErrorNote, EuterpeButton, EuterpeInput, StatTile, StatusBadge } from "../../ui";
import { api } from "../../lib/api";
import { useAction, useLoader } from "../../lib/hooks";
import type { DiscoveredPeer } from "../../lib/types";

/** The `host:port` a connect attempt should target for a discovered peer. */
function peerTarget(item: DiscoveredPeer): string {
  if (!item.address) return item.host;
  // IPv6 literals must be bracketed before the port is appended.
  const host = item.address.includes(":") ? `[${item.address}]` : item.address;
  return `${host}:${item.port}`;
}

/** A readable label for a discovered peer. */
function peerLabel(item: DiscoveredPeer): string {
  return item.device_name ?? item.device_id ?? item.host;
}

export default function RemoteDevicesSection() {
  const { t } = useTranslation();
  const hosting = useLoader(api.hosting, 4000);
  const discovered = useLoader(api.discoverPeers, 3000);
  const pairing = useLoader(api.pairing, 8000);
  const peers = useLoader(api.trustedPeers);
  const peer = useLoader(api.peer, 4000);
  const action = useAction();

  const [address, setAddress] = useState("");
  const [pin, setPin] = useState("");

  const toggleHosting = () => {
    void action.run(async () => {
      if (hosting.data?.enabled) {
        await api.stopHosting();
      } else {
        await api.startHosting();
      }
      hosting.reload();
    });
  };

  const connect = (target?: string) => {
    const value = (target ?? address).trim();
    if (!value) return;
    setAddress(value);
    const trusted = (peers.data ?? []).find((item) => item.last_address === value);
    void action.run(async () => {
      if (trusted) {
        await api.connectPeer(value, null, trusted.token);
      } else {
        await api.connectPeer(value, pin || null, null);
      }
      peer.reload();
      peers.reload();
    });
  };

  const peerList = discovered.data ?? hosting.data?.peers ?? [];

  return (
    <div className="space-y-4">
      {action.error && <ErrorNote message={action.error} />}

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <ContentSurface
          title={t("remoteDevices.thisMachine")}
          description={t("remoteDevices.thisMachineDesc")}
          actions={
            <EuterpeButton variant={hosting.data?.enabled ? "destructive" : "primary"} onClick={toggleHosting}>
              {hosting.data?.enabled ? <Unplug size={14} /> : <Plug size={14} />}
              {hosting.data?.enabled ? t("remoteDevices.stopHosting") : t("remoteDevices.startHosting")}
            </EuterpeButton>
          }
        >
          <div className="grid grid-cols-2 gap-3">
            <StatTile
              label={t("remoteDevices.status")}
              value={hosting.data?.enabled ? t("remoteDevices.hosting") : t("remoteDevices.notHosting")}
              hint={hosting.data?.address ?? t("remoteDevices.controlPlaneOffline")}
            />
            <StatTile
              label={t("remoteDevices.peersDiscovered")}
              value={String(peerList.length)}
              hint={t("remoteDevices.mdnsHint")}
            />
          </div>
        </ContentSurface>

        <ContentSurface
          title={t("remoteDevices.pairing")}
          description={t("remoteDevices.pairingDesc")}
          actions={
            <EuterpeButton
              variant="secondary"
              onClick={() => void action.run(async () => { await api.regeneratePin(); pairing.reload(); })}
            >
              <RefreshCw size={14} />
              {t("remoteDevices.newPin")}
            </EuterpeButton>
          }
        >
          <div className="space-y-3">
            <div className="flex items-center gap-3">
              <KeyRound size={16} className="text-accent" />
              <span className="font-mono text-2xl tracking-[0.4em] text-content">
                {pairing.data?.pin ?? "------"}
              </span>
            </div>
            <div>
              <div className="stat-label mb-1">{t("remoteDevices.pairedDevices")}</div>
              {(pairing.data?.pairedDevices.length ?? 0) === 0 ? (
                <p className="text-xs text-content-muted">{t("remoteDevices.noPairedDevices")}</p>
              ) : (
                <ul className="space-y-1">
                  {pairing.data?.pairedDevices.map((deviceId) => (
                    <li key={deviceId} className="flex items-center justify-between gap-2 text-xs">
                      <span className="truncate font-mono text-content-secondary">{deviceId}</span>
                      <EuterpeButton
                        variant="destructive"
                        onClick={() => void action.run(async () => { await api.revokeDevice(deviceId); pairing.reload(); })}
                      >
                        {t("remoteDevices.revoke")}
                      </EuterpeButton>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </div>
        </ContentSurface>
      </div>

      <ContentSurface
        title={t("remoteDevices.discoveredPeers")}
        description={t("remoteDevices.discoveredPeersDesc")}
        actions={<StatusBadge tone="neutral">{t("remoteDevices.foundCount", { count: peerList.length })}</StatusBadge>}
      >
        {peerList.length === 0 ? (
          <EmptyState
            icon={<Wifi size={22} />}
            title={t("remoteDevices.noPeers")}
            hint={t("remoteDevices.noPeersHint")}
          />
        ) : (
          <ul className="divide-y divide-surface-line">
            {peerList.map((item) => {
              const target = peerTarget(item);
              return (
                <li key={item.instance} className="flex items-center justify-between gap-3 py-2">
                  <div className="min-w-0">
                    <div className="truncate text-xs font-medium text-content">
                      {peerLabel(item)}
                    </div>
                    <div className="font-mono text-[11px] text-content-muted">
                      {target} · {item.platform ?? t("remoteDevices.unknown")} · v{item.app_version ?? "?"}
                    </div>
                  </div>
                  <EuterpeButton variant="primary" onClick={() => connect(target)}>
                    <Link2 size={13} />
                    {t("remoteDevices.connect")}
                  </EuterpeButton>
                </li>
              );
            })}
          </ul>
        )}
      </ContentSurface>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <ContentSurface title={t("remoteDevices.manualConnection")} description={t("remoteDevices.manualConnectionDesc")}>
          <div className="space-y-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-content-secondary" htmlFor="peer-address">
                {t("remoteDevices.address")}
              </label>
              <EuterpeInput
                id="peer-address"
                placeholder="192.168.1.20 or hostname:47810"
                value={address}
                onChange={(event) => setAddress(event.target.value)}
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-content-secondary" htmlFor="peer-pin">
                {t("remoteDevices.pairingPin")}
              </label>
              <EuterpeInput
                id="peer-pin"
                className="font-mono"
                placeholder="123456"
                value={pin}
                onChange={(event) => setPin(event.target.value)}
              />
            </div>
            <EuterpeButton variant="primary" disabled={!address.trim()} onClick={() => connect()}>
              <Plug size={14} />
              {t("remoteDevices.connect")}
            </EuterpeButton>
          </div>
        </ContentSurface>

        <ContentSurface
          title={t("remoteDevices.sessionTrusted")}
          description={t("remoteDevices.sessionTrustedDesc")}
          actions={
            peer.data?.connected ? (
              <EuterpeButton
                variant="destructive"
                onClick={() => void action.run(async () => { await api.disconnectPeer(); peer.reload(); })}
              >
                <Unplug size={14} />
                {t("remoteDevices.disconnect")}
              </EuterpeButton>
            ) : undefined
          }
        >
          <div className="space-y-3">
            {peer.data?.connected && peer.data.peer ? (
              <div className="rounded-md border border-accent/30 bg-accent/10 px-3 py-2 text-xs text-accent">
                <ShieldCheck size={13} className="mr-1 inline" />
                {t("remoteDevices.connectedTo", {
                  name: peer.data.peer.device_name,
                  platform: peer.data.peer.platform,
                  version: peer.data.peer.app_version,
                })}
              </div>
            ) : (
              <p className="text-xs text-content-muted">{t("remoteDevices.noActiveSession")}</p>
            )}

            <div>
              <div className="stat-label mb-1">{t("remoteDevices.trustedPeers")}</div>
              {(peers.data?.length ?? 0) === 0 ? (
                <p className="text-xs text-content-muted">{t("remoteDevices.nothingTrusted")}</p>
              ) : (
                <ul className="space-y-1">
                  {peers.data?.map((item) => (
                    <li key={item.device_id} className="flex items-center justify-between gap-2 text-xs">
                      <div className="min-w-0">
                        <div className="truncate text-content-secondary">{item.device_name}</div>
                        <div className="truncate font-mono text-[11px] text-content-muted">
                          {item.last_address ?? item.device_id}
                        </div>
                      </div>
                      <EuterpeButton
                        variant="destructive"
                        onClick={() => void action.run(async () => { await api.removeTrustedPeer(item.device_id); peers.reload(); })}
                      >
                        {t("remoteDevices.forget")}
                      </EuterpeButton>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </div>
        </ContentSurface>
      </div>
    </div>
  );
}

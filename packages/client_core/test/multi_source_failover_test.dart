import 'package:client_core/client_core.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('Subphase 5.1.2: MultiSourceFailoverManager replica ranking & failover', () {
    test('ranks online replicas by locality, DirectPlay, and RTT while skipping offline', () {
      final manager = MultiSourceFailoverManager(const [
        StreamReplicaCandidate(
          replicaId: 'cloud',
          nodeId: 'n-cloud',
          streamUrl: 'https://r2.example/movie.m3u8',
          tier: StreamReplicaTier.cloudObject,
          rttMs: 45,
        ),
        StreamReplicaCandidate(
          replicaId: 'offline_lan',
          nodeId: 'n-off',
          streamUrl: 'http://192.168.1.9:8080/movie.m3u8',
          tier: StreamReplicaTier.directLan,
          isOnline: false,
          rttMs: 1,
        ),
        StreamReplicaCandidate(
          replicaId: 'lan',
          nodeId: 'n-lan',
          streamUrl: 'http://192.168.1.5:8080/movie.m3u8',
          tier: StreamReplicaTier.directLan,
          rttMs: 3,
        ),
        StreamReplicaCandidate(
          replicaId: 'overlay',
          nodeId: 'n-ts',
          streamUrl: 'https://hub.tail.ts.net/movie.m3u8',
          tier: StreamReplicaTier.overlayMesh,
          rttMs: 18,
        ),
      ]);

      expect(
        manager.rankedReplicas.map((r) => r.replicaId).toList(),
        equals(['lan', 'overlay', 'cloud']),
      );
      expect(manager.selectPrimary()?.replicaId, equals('lan'));

      const snapshot = PlaybackSessionSnapshot(
        positionSeconds: 830,
        audioTrackId: 'en-5.1',
        subtitleTrackId: 'en-vtt',
        abrTierIndex: 1,
      );

      final t1 = manager.failover('lan', snapshot);
      expect(t1?.nextReplica.replicaId, equals('overlay'));
      expect(t1?.preservedSnapshot.positionSeconds, equals(830));
      expect(t1?.preservedSnapshot.audioTrackId, equals('en-5.1'));
      expect(t1?.preservedSnapshot.subtitleTrackId, equals('en-vtt'));
      expect(t1?.failoverCount, equals(1));

      final t2 = manager.failover('overlay', snapshot);
      expect(t2?.nextReplica.replicaId, equals('cloud'));
      expect(t2?.failoverCount, equals(2));

      expect(manager.failover('cloud', snapshot), isNull);
    });
  });
}

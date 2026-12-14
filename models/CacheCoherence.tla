-------------------------- MODULE CacheCoherence --------------------------
(* SPDX-License-Identifier: MIT OR Apache-2.0 *)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Readers, LayerCount, MaxVersion, MaxSnapshots, HasEnvironment, Fault

ASSUME /\ Readers # {}
       /\ LayerCount >= 1
       /\ MaxVersion >= 1
       /\ MaxSnapshots >= 2
       /\ HasEnvironment \in BOOLEAN
       /\ Fault \in {"None", "CallerMutation", "EarlyAck",
                    "MixedEnvironment", "TornPublication"}

Layers == 1..LayerCount
Sources == 0..LayerCount
Fields == {"base", "override"}
Versions == 0..MaxVersion
Ids == 0..MaxSnapshots
NoCell == <<0, 0, 0>>
Cells == {<<l, v, e>> : l \in Layers, v \in Versions, e \in Versions}
EmptyData == [f \in Fields |-> NoCell]
ZeroTags == [s \in Sources |-> 0]
ZeroEnvs == [l \in Layers |-> 0]

Expected(tags) ==
    [base |-> <<1, tags[1], tags[0]>>,
     override |-> <<LayerCount, tags[LayerCount], tags[0]>>]

Snapshot(tags, envs, data) == [tags |-> tags, envs |-> envs, value |-> data]
SnapshotType == [tags : [Sources -> Versions],
                 envs : [Layers -> Versions], value : [Fields -> Cells]]

EmptyReader ==
    [root |-> 0, sub |-> 0, expected |-> EmptyData,
     subExpected |-> NoCell, observed |-> EmptyData]

NewWorker(shutdown, failed, baselinePublished, baselineAck) ==
    [phase |-> "idle", next |-> 0, fresh |-> TRUE,
     tags |-> ZeroTags, envs |-> ZeroEnvs, data |-> EmptyData,
     shutdown |-> shutdown, failed |-> failed,
     baselinePublished |-> baselinePublished, baselineAck |-> baselineAck]

VARIABLES source, cache, worker, clients
vars == <<source, cache, worker, clients>>

Init ==
    /\ source = ZeroTags
    /\ cache = [heap |-> <<>>, sealed |-> <<>>, published |-> 0,
                ack |-> ZeroTags]
    /\ worker = [NewWorker(FALSE, FALSE, 0, ZeroTags) EXCEPT !.phase = "env"]
    /\ clients = [r \in Readers |-> EmptyReader]

(* Source version changes are external, not writes to published objects. *)
ChangeSource(s) ==
    /\ s \in Sources
    /\ (s # 0 \/ HasEnvironment)
    /\ \E version \in Versions \ {source[s]} :
         source' = [source EXCEPT ![s] = version]
    /\ UNCHANGED <<cache, worker, clients>>

StartPoll ==
    /\ worker.phase = "idle"
    /\ ~worker.shutdown
    /\ cache.published > 0
    /\ Len(cache.heap) < MaxSnapshots
    /\ worker' = [NewWorker(FALSE, FALSE, cache.published, cache.ack)
                  EXCEPT !.phase = "check"]
    /\ UNCHANGED <<source, cache, clients>>

(* Freshness checks have distinct linearization points, just like fetches. *)
CheckFreshness ==
    /\ worker.phase = "check"
    /\ worker.next \in Sources
    /\ \E fresh \in BOOLEAN :
         /\ fresh => cache.ack[worker.next] = source[worker.next]
         /\ worker' = [worker EXCEPT !.next = @ + 1,
                                    !.fresh = @ /\ fresh]
    /\ UNCHANGED <<source, cache, clients>>

FinishCheck ==
    /\ worker.phase = "check"
    /\ worker.next = LayerCount + 1
    /\ worker' = IF worker.fresh
                  THEN NewWorker(worker.shutdown, FALSE, 0, ZeroTags)
                  ELSE [worker EXCEPT !.phase = "env"]
    /\ UNCHANGED <<source, cache, clients>>

FetchEnvironment ==
    /\ worker.phase = "env"
    /\ worker' = [worker EXCEPT !.tags[0] = source[0],
                               !.next = 1, !.phase = "layer"]
    /\ UNCHANGED <<source, cache, clients>>

(* A cell fingerprints its layer, source version, and evaluation environment.
   The base supplies both fields; later layers override only "override". *)
FetchLayer ==
    /\ worker.phase = "layer"
    /\ LET l == worker.next
           env == IF Fault = "MixedEnvironment" THEN source[0]
                  ELSE worker.tags[0]
           fields == IF l = 1 THEN Fields ELSE {"override"}
       IN /\ worker' = [worker EXCEPT
                 !.tags[l] = source[l],
                 !.envs[l] = env,
                 !.data = [f \in Fields |->
                     IF f \in fields THEN <<l, source[l], env>> ELSE @ [f]],
                 !.next = l + 1,
                 !.phase = IF l = LayerCount THEN "convert" ELSE "layer"]
          /\ cache' = IF Fault = "EarlyAck"
                       THEN [cache EXCEPT !.ack[l] = source[l]]
                       ELSE cache
    /\ UNCHANGED <<source, clients>>

Convert ==
    /\ worker.phase = "convert"
    /\ worker' = [worker EXCEPT !.phase = "ack"]
    /\ UNCHANGED <<source, cache, clients>>

(* Any fetch/parse/evaluation/typed conversion may fail. No partial commit. *)
Fail ==
    /\ worker.phase \in {"env", "layer", "convert"}
    /\ worker' = IF cache.published = 0
                  THEN [NewWorker(worker.shutdown, TRUE,
                                  worker.baselinePublished, worker.baselineAck)
                        EXCEPT !.phase = "failed"]
                  ELSE NewWorker(worker.shutdown, TRUE,
                                 worker.baselinePublished, worker.baselineAck)
    /\ UNCHANGED <<source, cache, clients>>

Acknowledge ==
    /\ worker.phase = "ack"
    /\ cache' = [cache EXCEPT !.ack = worker.tags]
    /\ worker' = [worker EXCEPT !.phase = "publish"]
    /\ UNCHANGED <<source, clients>>

Publish ==
    /\ worker.phase = "publish"
    /\ Len(cache.heap) < MaxSnapshots
    /\ LET candidate == Snapshot(worker.tags, worker.envs, worker.data)
           actual == IF Fault = "TornPublication" /\ cache.published > 0
                     THEN [candidate EXCEPT
                           !.value["base"] = cache.heap[cache.published].value["base"]]
                     ELSE candidate
       IN cache' = [cache EXCEPT !.heap = Append(@, actual),
                                !.sealed = Append(@, actual),
                                !.published = Len(cache.heap) + 1]
    /\ worker' = NewWorker(worker.shutdown, FALSE, 0, ZeroTags)
    /\ UNCHANGED <<source, clients>>

DropFetcher ==
    /\ cache.published > 0
    /\ ~worker.shutdown
    /\ worker' = [worker EXCEPT !.shutdown = TRUE]
    /\ UNCHANGED <<source, cache, clients>>

Acquire(r) ==
    /\ cache.published > 0
    /\ ~worker.shutdown
    /\ clients[r].root = 0
    /\ clients' = [clients EXCEPT
          ![r].root = cache.published,
          ![r].expected = cache.heap[cache.published].value,
          ![r].observed = EmptyData]
    /\ UNCHANGED <<source, cache, worker>>

ReadField(r, f) ==
    /\ clients[r].root > 0
    /\ clients' = [clients EXCEPT
          ![r].observed[f] = cache.heap[clients[r].root].value[f]]
    /\ UNCHANGED <<source, cache, worker>>

Project(r) ==
    /\ clients[r].root > 0
    /\ clients' = [clients EXCEPT
          ![r].sub = clients[r].root,
          ![r].subExpected = cache.heap[clients[r].root].value["override"]]
    /\ UNCHANGED <<source, cache, worker>>

ReleaseRoot(r) ==
    /\ clients[r].root > 0
    /\ clients' = [clients EXCEPT ![r].root = 0,
                                 ![r].expected = EmptyData,
                                 ![r].observed = EmptyData]
    /\ UNCHANGED <<source, cache, worker>>

ReleaseSub(r) ==
    /\ clients[r].sub > 0
    /\ clients' = [clients EXCEPT ![r].sub = 0, ![r].subExpected = NoCell]
    /\ UNCHANGED <<source, cache, worker>>

(* Negative control: safe Rust interior mutability can expose this capability. *)
CallerMutation ==
    /\ Fault = "CallerMutation"
    /\ \E r \in Readers :
         /\ clients[r].root > 0
         /\ cache' = [cache EXCEPT
               !.heap[clients[r].root].value["base"] = NoCell]
    /\ UNCHANGED <<source, worker, clients>>

Next ==
    \/ \E s \in Sources : ChangeSource(s)
    \/ StartPoll \/ CheckFreshness \/ FinishCheck
    \/ FetchEnvironment \/ FetchLayer \/ Convert \/ Fail
    \/ Acknowledge \/ Publish \/ DropFetcher
    \/ \E r \in Readers :
         \/ Acquire(r) \/ Project(r) \/ ReleaseRoot(r) \/ ReleaseSub(r)
         \/ \E f \in Fields : ReadField(r, f)
    \/ CallerMutation

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ source \in [Sources -> Versions]
    /\ cache.heap \in Seq([tags : [Sources -> Versions],
                           envs : [Layers -> Versions],
                           value : [Fields -> Cells \cup {NoCell}]])
    /\ cache.sealed \in Seq(SnapshotType)
    /\ Len(cache.heap) = Len(cache.sealed)
    /\ Len(cache.heap) <= MaxSnapshots
    /\ cache.published = Len(cache.heap)
    /\ cache.ack \in [Sources -> Versions]
    /\ worker \in [
         phase : {"idle", "check", "env", "layer", "convert",
                  "ack", "publish", "failed"},
         next : 0..(LayerCount + 1), fresh : BOOLEAN,
         tags : [Sources -> Versions], envs : [Layers -> Versions],
         data : [Fields -> Cells \cup {NoCell}],
         shutdown : BOOLEAN, failed : BOOLEAN,
         baselinePublished : Ids, baselineAck : [Sources -> Versions]]
    /\ clients \in [Readers -> [
         root : 0..Len(cache.heap), sub : 0..Len(cache.heap),
         expected : [Fields -> Cells \cup {NoCell}],
         subExpected : Cells \cup {NoCell},
         observed : [Fields -> Cells \cup {NoCell}]]]

ReaderStability ==
    \A r \in Readers :
      /\ (clients[r].root > 0 =>
            /\ cache.heap[clients[r].root].value = clients[r].expected
            /\ \A f \in Fields :
                 clients[r].observed[f] \in {NoCell, clients[r].expected[f]})
      /\ (clients[r].sub > 0 =>
            cache.heap[clients[r].sub].value["override"] = clients[r].subExpected)

ImmutableHistory == cache.heap = cache.sealed

SingleEnvironment ==
    \A i \in 1..Len(cache.heap) :
        cache.heap[i].envs = [l \in Layers |-> cache.heap[i].tags[0]]

PublishedSnapshotsValid ==
    \A i \in 1..Len(cache.heap) :
        cache.heap[i].value = Expected(cache.heap[i].tags)

NoEarlyAcknowledgement ==
    worker.phase \in {"check", "env", "layer", "convert", "ack", "failed"} =>
        /\ cache.published = worker.baselinePublished
        /\ cache.ack = worker.baselineAck

FailedRefreshPreservesCache ==
    worker.failed =>
        /\ cache.published = worker.baselinePublished
        /\ cache.ack = worker.baselineAck

PublicationTracksAcknowledgement ==
    /\ (worker.phase = "publish" => cache.ack = worker.tags)
    /\ (worker.phase = "idle" /\ cache.published > 0 =>
          cache.ack = cache.heap[cache.published].tags)

ReaderSymmetry == Permutations(Readers)

(* Negated reachability targets, checked only by dedicated runner cases. *)
NoOverlappingGenerations ==
    ~(\E a, b \in Readers :
        /\ clients[a].root > 0
        /\ clients[b].root > 0
        /\ clients[a].root # clients[b].root)

NoRetainedSubAfterTwoReplacements ==
    ~(\E r \in Readers :
        /\ worker.shutdown
        /\ clients[r].root = 0
        /\ clients[r].sub > 0
        /\ cache.published >= clients[r].sub + 2)
=============================================================================

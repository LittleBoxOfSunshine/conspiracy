---- MODULE CacheCoherence_TTrace_1796961166 ----
EXTENDS Sequences, CacheCoherence_TEConstants, TLCExt, Toolbox, Naturals, TLC, CacheCoherence

_expression ==
    LET CacheCoherence_TEExpression == INSTANCE CacheCoherence_TEExpression
    IN CacheCoherence_TEExpression!expression
----

_trace ==
    LET CacheCoherence_TETrace == INSTANCE CacheCoherence_TETrace
    IN CacheCoherence_TETrace!trace
----

_inv ==
    ~(
        TLCGet("level") = Len(_TETrace)
        /\
        cache = ([heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 3, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)])
        /\
        clients = ((r1 :> [root |-> 0, sub |-> 1, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<2, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]))
        /\
        source = ((0 :> 0 @@ 1 :> 0 @@ 2 :> 0))
        /\
        worker = ([tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> TRUE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "idle", next |-> 0, fresh |-> TRUE])
    )
----

_init ==
    /\ source = _TETrace[1].source
    /\ clients = _TETrace[1].clients
    /\ worker = _TETrace[1].worker
    /\ cache = _TETrace[1].cache
----

_next ==
    /\ \E i,j \in DOMAIN _TETrace:
        /\ \/ /\ j = i + 1
              /\ i = TLCGet("level")
        /\ source  = _TETrace[i].source
        /\ source' = _TETrace[j].source
        /\ clients  = _TETrace[i].clients
        /\ clients' = _TETrace[j].clients
        /\ worker  = _TETrace[i].worker
        /\ worker' = _TETrace[j].worker
        /\ cache  = _TETrace[i].cache
        /\ cache' = _TETrace[j].cache

\* Uncomment the ASSUME below to write the states of the error trace
\* to the given file in Json format. Note that you can pass any tuple
\* to `JsonSerialize`. For example, a sub-sequence of _TETrace.
    \* ASSUME
    \*     LET J == INSTANCE Json
    \*         IN J!JsonSerialize("CacheCoherence_TTrace_1796961166.json", _TETrace)

=============================================================================

 Note that you can extract this module `CacheCoherence_TEExpression`
  to a dedicated file to reuse `expression` (the module in the 
  dedicated `CacheCoherence_TEExpression.tla` file takes precedence 
  over the module `CacheCoherence_TEExpression` below).

---- MODULE CacheCoherence_TEExpression ----
EXTENDS Sequences, CacheCoherence_TEConstants, TLCExt, Toolbox, Naturals, TLC, CacheCoherence

expression == 
    [
        \* To hide variables of the `CacheCoherence` spec from the error trace,
        \* remove the variables below.  The trace will be written in the order
        \* of the fields of this record.
        source |-> source
        ,clients |-> clients
        ,worker |-> worker
        ,cache |-> cache
        
        \* Put additional constant-, state-, and action-level expressions here:
        \* ,_stateNumber |-> _TEPosition
        \* ,_sourceUnchanged |-> source = source'
        
        \* Format the `source` variable as Json value.
        \* ,_sourceJson |->
        \*     LET J == INSTANCE Json
        \*     IN J!ToJson(source)
        
        \* Lastly, you may build expressions over arbitrary sets of states by
        \* leveraging the _TETrace operator.  For example, this is how to
        \* count the number of times a spec variable changed up to the current
        \* state in the trace.
        \* ,_sourceModCount |->
        \*     LET F[s \in DOMAIN _TETrace] ==
        \*         IF s = 1 THEN 0
        \*         ELSE IF _TETrace[s].source # _TETrace[s-1].source
        \*             THEN 1 + F[s-1] ELSE F[s-1]
        \*     IN F[_TEPosition - 1]
    ]

=============================================================================



Parsing and semantic processing can take forever if the trace below is long.
 In this case, it is advised to uncomment the module below to deserialize the
 trace from a generated binary file.

\*
\*---- MODULE CacheCoherence_TETrace ----
\*EXTENDS IOUtils, CacheCoherence_TEConstants, TLC, CacheCoherence
\*
\*trace == IODeserialize("CacheCoherence_TTrace_1796961166.bin", TRUE)
\*
\*=============================================================================
\*

---- MODULE CacheCoherence_TETrace ----
EXTENDS CacheCoherence_TEConstants, TLC, CacheCoherence

trace == 
    <<
    ([cache |-> [heap |-> <<>>, sealed |-> <<>>, published |-> 0, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "env", next |-> 0, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<>>, sealed |-> <<>>, published |-> 0, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "layer", next |-> 1, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<>>, sealed |-> <<>>, published |-> 0, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<1, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "layer", next |-> 2, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<>>, sealed |-> <<>>, published |-> 0, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "convert", next |-> 3, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<>>, sealed |-> <<>>, published |-> 0, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "ack", next |-> 3, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<>>, sealed |-> <<>>, published |-> 0, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "publish", next |-> 3, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "idle", next |-> 0, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "check", next |-> 0, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "check", next |-> 1, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "check", next |-> 2, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "check", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "env", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "layer", next |-> 1, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<1, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "layer", next |-> 2, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "convert", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "ack", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 0, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "publish", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 1, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 1, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "publish", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "idle", next |-> 0, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "check", next |-> 0, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "check", next |-> 1, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "check", next |-> 2, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "check", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "env", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "layer", next |-> 1, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<1, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "layer", next |-> 2, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "convert", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "ack", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 2, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 2, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "publish", next |-> 3, fresh |-> FALSE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 3, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> FALSE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "idle", next |-> 0, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 3, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 0, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<0, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> TRUE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "idle", next |-> 0, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 3, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 1, sub |-> 1, expected |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>], subExpected |-> <<2, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> TRUE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "idle", next |-> 0, fresh |-> TRUE]]),
    ([cache |-> [heap |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, sealed |-> <<[tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]], [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, value |-> [base |-> <<1, 0, 0>>, override |-> <<2, 0, 0>>]]>>, published |-> 3, ack |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0)],clients |-> (r1 :> [root |-> 0, sub |-> 1, expected |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], subExpected |-> <<2, 0, 0>>, observed |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>]]),source |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0),worker |-> [tags |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), envs |-> <<0, 0>>, data |-> [base |-> <<0, 0, 0>>, override |-> <<0, 0, 0>>], shutdown |-> TRUE, failed |-> FALSE, baselinePublished |-> 0, baselineAck |-> (0 :> 0 @@ 1 :> 0 @@ 2 :> 0), phase |-> "idle", next |-> 0, fresh |-> TRUE]])
    >>
----


=============================================================================

---- MODULE CacheCoherence_TEConstants ----
EXTENDS CacheCoherence

CONSTANTS r1

=============================================================================

---- CONFIG CacheCoherence_TTrace_1796961166 ----
CONSTANTS
    Readers = { r1 }
    LayerCount = 2
    MaxVersion = 1
    MaxSnapshots = 3
    HasEnvironment = TRUE
    Fault = "None"
    r1 = r1

INVARIANT
    _inv

CHECK_DEADLOCK
    \* CHECK_DEADLOCK off because of PROPERTY or INVARIANT above.
    FALSE

INIT
    _init

NEXT
    _next

CONSTANT
    _TETrace <- _trace

ALIAS
    _expression
=============================================================================
\* Generated on Thu Dec 10 20:22:01 PST 2026
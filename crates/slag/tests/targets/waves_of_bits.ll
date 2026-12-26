target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.StructuredBuffer<vector<int, 3> >" = type { <3 x i32> }
%"class.RWStructuredBuffer<vector<int, 4> >" = type { <4 x i32> }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind
declare i1 @dx.op.waveReadLaneFirst.i1(i32, i1) #2

; Function Attrs: nounwind
declare i32 @dx.op.waveActiveBit.i32(i32, i32, i8) #2

; Function Attrs: nounwind
declare i32 @dx.op.quadOp.i32(i32, i32, i8) #2

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #2

define void @exchange() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  %4 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %1, i32 %3, i32 0)  ; BufferLoad(srv,index,wot)
  %5 = extractvalue %dx.types.ResRet.i32 %4, 0
  %6 = extractvalue %dx.types.ResRet.i32 %4, 1
  %7 = extractvalue %dx.types.ResRet.i32 %4, 2
  %8 = icmp sgt i32 %5, 9
  %9 = icmp sgt i32 %6, 9
  %10 = call i1 @dx.op.waveReadLaneFirst.i1(i32 118, i1 %8)  ; WaveReadLaneFirst(value)
  %11 = call i1 @dx.op.waveReadLaneFirst.i1(i32 118, i1 %9)  ; WaveReadLaneFirst(value)
  %12 = zext i1 %10 to i32
  %13 = call i32 @dx.op.waveActiveBit.i32(i32 120, i32 %12, i8 1)  ; WaveActiveBit(value,op)
  %14 = icmp ne i32 %13, 0
  %15 = zext i1 %11 to i32
  %16 = call i32 @dx.op.quadOp.i32(i32 123, i32 %15, i8 0)  ; QuadOp(value,op)
  %17 = icmp ne i32 %16, 0
  %18 = call i32 @dx.op.waveActiveBit.i32(i32 120, i32 %5, i8 0)  ; WaveActiveBit(value,op)
  %19 = call i32 @dx.op.waveActiveBit.i32(i32 120, i32 %6, i8 0)  ; WaveActiveBit(value,op)
  %20 = call i32 @dx.op.waveActiveBit.i32(i32 120, i32 %7, i8 0)  ; WaveActiveBit(value,op)
  %21 = select i1 %14, i1 %17, i1 false
  %22 = select i1 %21, i32 1, i32 0
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %2, i32 %3, i32 0, i32 %18, i32 %19, i32 %20, i32 %22, i8 15)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{!5, !8, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.StructuredBuffer<vector<int, 3> >"* undef, !"numbers", i32 0, i32 0, i32 1, i32 12, i32 0, !7}
!7 = !{i32 1, i32 12}
!8 = !{!9}
!9 = !{i32 0, %"class.RWStructuredBuffer<vector<int, 4> >"* undef, !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 16}
!11 = !{void ()* @exchange, !"exchange", null, !4, !12}
!12 = !{i32 0, i64 524304, i32 4, !13}
!13 = !{i32 8, i32 8, i32 1}

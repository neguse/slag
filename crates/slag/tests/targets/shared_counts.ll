target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Histogram = type { [9 x i32] }
%"class.RWStructuredBuffer<Histogram>" = type { %struct.Histogram }
%"class.RWStructuredBuffer<int>" = type { i32 }
%dx.types.Handle = type { i8* }

@hits = addrspace(3) global i32 undef, align 4
@bits = addrspace(3) global [4 x i32] undef, align 4
@sums.0 = addrspace(3) global i32 undef, align 4
@sums.1 = addrspace(3) global [8 x i32] undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind
declare i32 @dx.op.atomicBinOp.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #2

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #3

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #2

define void @tally() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  %4 = atomicrmw add i32 addrspace(3)* @hits, i32 1 seq_cst
  %5 = atomicrmw add i32 addrspace(3)* @hits, i32 1 seq_cst
  %6 = sdiv i32 %3, 32
  %7 = srem i32 %6, 4
  %8 = srem i32 %3, 32
  %9 = and i32 %8, 31
  %10 = shl i32 1, %9
  %11 = getelementptr [4 x i32], [4 x i32] addrspace(3)* @bits, i32 0, i32 %7
  %12 = atomicrmw or i32 addrspace(3)* %11, i32 %10 seq_cst
  %13 = srem i32 %3, 8
  %14 = atomicrmw add i32 addrspace(3)* @sums.0, i32 1 seq_cst
  %15 = getelementptr [8 x i32], [8 x i32] addrspace(3)* @sums.1, i32 0, i32 %13
  %16 = atomicrmw add i32 addrspace(3)* %15, i32 1 seq_cst
  %17 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %1, i32 0, i32 1, i32 0, i32 undef, i32 1)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %18 = mul i32 %13, 4
  %19 = add i32 %18, 4
  %20 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %1, i32 0, i32 1, i32 %19, i32 undef, i32 1)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %21 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %2, i32 0, i32 0, i32 0, i32 undef, i32 1)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  call void @dx.op.barrier(i32 80, i32 9)  ; Barrier(barrierMode)
  %22 = add i32 %3, 1
  %23 = load i32, i32 addrspace(3)* @hits, align 4
  %24 = getelementptr [4 x i32], [4 x i32] addrspace(3)* @bits, i32 0, i32 0
  %25 = load i32, i32 addrspace(3)* %24, align 4
  %26 = add i32 %23, %25
  %27 = load i32, i32 addrspace(3)* @sums.0, align 4
  %28 = add i32 %26, %27
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %2, i32 %22, i32 0, i32 %28, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }
attributes #3 = { noduplicate nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, null, null}
!5 = !{!6, !8}
!6 = !{i32 0, %"class.RWStructuredBuffer<Histogram>"* undef, !"histograms", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 36}
!8 = !{i32 1, %"class.RWStructuredBuffer<int>"* undef, !"result", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !9}
!9 = !{i32 1, i32 4}
!10 = !{void ()* @tally, !"tally", null, !4, !11}
!11 = !{i32 0, i64 16, i32 4, !12}
!12 = !{i32 64, i32 1, i32 1}

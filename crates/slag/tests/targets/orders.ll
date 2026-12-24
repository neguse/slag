target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Job = type { [2 x i32] }
%"class.RWStructuredBuffer<Job>" = type { %struct.Job }
%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }

@shared_weight = addrspace(3) global float undef, align 4
@taken = addrspace(3) global i32 undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #3

; Function Attrs: nounwind
declare i32 @dx.op.atomicBinOp.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #3

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #3

; Function Attrs: nounwind
declare i32 @dx.op.atomicCompareExchange.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #3

define void @work() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 2, i32 3, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %5 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  %6 = icmp eq i32 %5, 0
  br i1 %6, label %7, label %13

; <label>:7                                       ; preds = %0
  %8 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 %4, i32 4)  ; BufferLoad(srv,index,wot)
  %9 = extractvalue %dx.types.ResRet.f32 %8, 0
  store float %9, float addrspace(3)* @shared_weight, align 4
  call void @dx.op.barrier(i32 80, i32 8)  ; Barrier(barrierMode)
  %10 = atomicrmw xchg i32 addrspace(3)* @taken, i32 1 seq_cst
  %11 = add i32 %4, 8
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 %11, i32 0, i32 7, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.barrier(i32 80, i32 2)  ; Barrier(barrierMode)
  %12 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %2, i32 8, i32 1, i32 0, i32 undef, i32 1)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  br label %19

; <label>:13                                      ; preds = %0
  %14 = atomicrmw or i32 addrspace(3)* @taken, i32 0 seq_cst
  call void @dx.op.barrier(i32 80, i32 8)  ; Barrier(barrierMode)
  %15 = icmp ne i32 %14, 0
  br i1 %15, label %16, label %18

; <label>:16                                      ; preds = %13
  %17 = load float, float addrspace(3)* @shared_weight, align 4
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %3, i32 %4, i32 0, float %17, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %18

; <label>:18                                      ; preds = %16, %13
  br label %19

; <label>:19                                      ; preds = %18, %7
  call void @dx.op.barrier(i32 80, i32 2)  ; Barrier(barrierMode)
  %20 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %2, i32 8, i32 0, i32 0, i32 undef, i32 2)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  call void @dx.op.barrier(i32 80, i32 2)  ; Barrier(barrierMode)
  %21 = icmp eq i32 %20, 1
  br i1 %21, label %22, label %24

; <label>:22                                      ; preds = %19
  call void @dx.op.barrier(i32 80, i32 2)  ; Barrier(barrierMode)
  %23 = call i32 @dx.op.atomicCompareExchange.i32(i32 79, %dx.types.Handle %2, i32 2, i32 0, i32 undef, i32 3, i32 4)  ; AtomicCompareExchange(handle,offset0,offset1,offset2,compareValue,newValue)
  call void @dx.op.barrier(i32 80, i32 2)  ; Barrier(barrierMode)
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 0, i32 0, i32 %23, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %24

; <label>:24                                      ; preds = %22, %19
  %25 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %2, i32 0, i32 3, i32 0, i32 undef, i32 1)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %26 = icmp eq i32 %5, 1
  br i1 %26, label %27, label %28

; <label>:27                                      ; preds = %24
  call void @dx.op.barrier(i32 80, i32 2)  ; Barrier(barrierMode)
  br label %28

; <label>:28                                      ; preds = %27, %24
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { noduplicate nounwind }
attributes #3 = { nounwind }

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
!5 = !{!6, !7, !9}
!6 = !{i32 0, %"class.RWStructuredBuffer<Job>"* undef, !"jobs", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !2}
!7 = !{i32 1, %"class.RWStructuredBuffer<unsigned int>"* undef, !"state", i32 0, i32 2, i32 1, i32 12, i1 false, i1 false, i1 false, !8}
!8 = !{i32 1, i32 4}
!9 = !{i32 2, %"class.RWStructuredBuffer<float>"* undef, !"results", i32 0, i32 3, i32 1, i32 12, i1 false, i1 false, i1 false, !8}
!10 = !{void ()* @work, !"work", null, !4, !11}
!11 = !{i32 0, i64 16, i32 4, !12}
!12 = !{i32 8, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Job = type { [2 x i32] }
%"class.RWStructuredBuffer<Job>" = type { %struct.Job }
%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #0

; Function Attrs: nounwind
declare i32 @dx.op.atomicBinOp.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #1

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.discard(i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32, %dx.types.Handle, i32, i32) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

define void @paint() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %1, i32 2, i32 1, i32 0, i32 undef, i32 0)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  call void @dx.op.barrier(i32 80, i32 2)  ; Barrier(barrierMode)
  %4 = icmp eq i32 %3, 0
  br i1 %4, label %5, label %6

; <label>:5                                       ; preds = %0
  call void @dx.op.discard(i32 82, i1 true)  ; Discard(condition)
  br label %6

; <label>:6                                       ; preds = %5, %0
  %7 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 8, i32 4)  ; BufferLoad(srv,index,wot)
  %8 = extractvalue %dx.types.ResRet.f32 %7, 0
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }
attributes #2 = { noduplicate nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!9}
!dx.entryPoints = !{!10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 0}
!4 = !{null, !5, null, null}
!5 = !{!6, !7}
!6 = !{i32 0, %"class.RWStructuredBuffer<Job>"* undef, !"jobs", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !2}
!7 = !{i32 1, %"class.RWStructuredBuffer<unsigned int>"* undef, !"state", i32 0, i32 2, i32 1, i32 12, i1 false, i1 false, i1 false, !8}
!8 = !{i32 1, i32 4}
!9 = !{[2 x i32] [i32 0, i32 4]}
!10 = !{void ()* @paint, !"paint", !11, !4, !16}
!11 = !{null, !12, null}
!12 = !{!13}
!13 = !{i32 0, !"SV_Target", i8 9, i8 16, !14, i8 0, i32 1, i8 4, i32 0, i8 0, !15}
!14 = !{i32 0}
!15 = !{i32 3, i32 15}
!16 = !{i32 0, i64 16}
